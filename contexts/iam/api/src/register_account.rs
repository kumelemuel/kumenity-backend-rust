use super::{
    api_error_http_response::ApiErrorHttpResponse, codes,
    requests::sign_up::RegisterAccountHttpRequest,
    responses::signed_up::RegisterAccountHttpResponse, unexpected::unexpected,
};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_application::{
    commands::register_account::{
        PasswordRejection, RegisterAccountCommand, RegisterAccountError, RegisterAccountField,
        RegisterAccountResource,
    },
    errors::{conflict::Conflict, validation::Validation},
    ports::inbound::register_account_use_case::RegisterAccountUseCase,
};
use kernel::{Failure, FaultReporter};
use std::sync::Arc;

/// `POST /auth/register`.
pub async fn register(
    State((use_case, faults)): State<(Arc<dyn RegisterAccountUseCase>, Arc<dyn FaultReporter>)>,
    Json(request): Json<RegisterAccountHttpRequest>,
) -> Response {
    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match use_case
        .execute(RegisterAccountCommand::from(request))
        .await
    {
        Ok(result) => (
            StatusCode::CREATED,
            Json(RegisterAccountHttpResponse::from(result)),
        )
            .into_response(),
        Err(Failure::Expected(error)) => match error {
            RegisterAccountError::Validation(leaf) => validation(leaf),
            RegisterAccountError::Conflict(leaf) => conflict(leaf),
        },
        Err(Failure::Unexpected(fault)) => unexpected(&fault, faults.as_ref()),
    }
}

/// One helper per leaf (ERR-4). One code per field, and per reason when the
/// field carries one, with no wildcard: a new field or password reason does
/// not compile until it has its code.
fn validation(leaf: Validation<RegisterAccountField>) -> Response {
    let (code, message) = match leaf.field {
        RegisterAccountField::Password(PasswordRejection::TooShort) => (
            codes::IAM_PASSWORD_TOO_SHORT,
            codes::IAM_PASSWORD_TOO_SHORT_MESSAGE,
        ),
        RegisterAccountField::Username => (
            codes::IAM_INVALID_USERNAME,
            codes::IAM_INVALID_USERNAME_MESSAGE,
        ),
        RegisterAccountField::Email => (codes::IAM_INVALID_EMAIL, codes::IAM_INVALID_EMAIL_MESSAGE),
    };
    error(StatusCode::BAD_REQUEST, code, message)
}

fn conflict(leaf: Conflict<RegisterAccountResource>) -> Response {
    let (code, message) = match leaf.resource {
        RegisterAccountResource::Email => (
            codes::IAM_ACCOUNT_EMAIL_ALREADY_EXISTS,
            codes::IAM_ACCOUNT_EMAIL_ALREADY_EXISTS_MESSAGE,
        ),
        RegisterAccountResource::Username => (
            codes::IAM_ACCOUNT_USERNAME_ALREADY_EXISTS,
            codes::IAM_ACCOUNT_USERNAME_ALREADY_EXISTS_MESSAGE,
        ),
    };
    error(StatusCode::CONFLICT, code, message)
}

/// Body `{code, message}` of today (until Problem Details, R30).
fn error(status: StatusCode, code: &str, message: &str) -> Response {
    let body = ApiErrorHttpResponse {
        code: code.to_string(),
        message: message.to_string(),
    };
    (status, Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{D7_BODY, SpyFaultReporterAdapter, body_of},
        *,
    };
    use iam_application::{commands::register_account::RegisterAccountResponse, testing::block_on};
    use kernel::{BoxFuture, Fault};
    use std::future::ready;

    /// Always answers the same outcome.
    struct StubRegisterAccountUseCase(fn() -> Failure<RegisterAccountError>);

    impl RegisterAccountUseCase for StubRegisterAccountUseCase {
        fn execute(
            &self,
            _command: RegisterAccountCommand,
        ) -> BoxFuture<'_, Result<RegisterAccountResponse, Failure<RegisterAccountError>>> {
            Box::pin(ready(Err((self.0)())))
        }
    }

    fn respond(outcome: fn() -> Failure<RegisterAccountError>) -> Response {
        respond_reporting_to(outcome, Arc::new(SpyFaultReporterAdapter::default()))
    }

    fn respond_reporting_to(
        outcome: fn() -> Failure<RegisterAccountError>,
        faults: Arc<SpyFaultReporterAdapter>,
    ) -> Response {
        let use_case: Arc<dyn RegisterAccountUseCase> =
            Arc::new(StubRegisterAccountUseCase(outcome));
        let request = RegisterAccountHttpRequest {
            username: "ana".to_string(),
            email: "ana@example.com".to_string(),
            password: "s3cret-password".to_string(),
        };
        block_on(register(State((use_case, faults)), Json(request)))
    }

    #[test]
    fn a_fault_returns_500_with_the_d7_body() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = respond_reporting_to(
            || Failure::Unexpected(Fault::new("db.internal:5432 refused")),
            faults.clone(),
        );

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_of(response), D7_BODY);
        assert_eq!(
            faults.reported(),
            vec!["db.internal:5432 refused".to_string()]
        );
    }

    fn assert_body(response: Response, status: StatusCode, code: &str, message: &str) {
        assert_eq!(response.status(), status);
        assert_eq!(
            body_of(response),
            format!(r#"{{"code":"{code}","message":"{message}"}}"#)
        );
    }

    #[test]
    fn a_password_validation_returns_400_iam_password_too_short() {
        assert_body(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterAccountField::Password(PasswordRejection::TooShort),
                })
            }),
            StatusCode::BAD_REQUEST,
            "IAM_PASSWORD_TOO_SHORT",
            "Password must be at least 8 characters long.",
        );
    }

    #[test]
    fn a_username_validation_returns_400_iam_invalid_username() {
        assert_body(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterAccountField::Username,
                })
            }),
            StatusCode::BAD_REQUEST,
            "IAM_INVALID_USERNAME",
            "Please enter a valid username.",
        );
    }

    #[test]
    fn an_email_validation_returns_400_iam_invalid_email() {
        assert_body(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterAccountField::Email,
                })
            }),
            StatusCode::BAD_REQUEST,
            "IAM_INVALID_EMAIL",
            "Please enter a valid email address.",
        );
    }

    #[test]
    fn an_email_conflict_returns_409_iam_account_email_already_exists() {
        assert_body(
            respond(|| {
                Failure::expected(Conflict {
                    resource: RegisterAccountResource::Email,
                })
            }),
            StatusCode::CONFLICT,
            "IAM_ACCOUNT_EMAIL_ALREADY_EXISTS",
            "This email is already in use.",
        );
    }

    #[test]
    fn a_username_conflict_returns_409_iam_account_username_already_exists() {
        assert_body(
            respond(|| {
                Failure::expected(Conflict {
                    resource: RegisterAccountResource::Username,
                })
            }),
            StatusCode::CONFLICT,
            "IAM_ACCOUNT_USERNAME_ALREADY_EXISTS",
            "This username is already in use.",
        );
    }
}
