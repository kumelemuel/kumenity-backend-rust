use super::api_error_http_response::ApiErrorHttpResponse;
use crate::{
    application::{
        commands::register_account::{RegisterAccountCommand, RegisterAccountError},
        errors::{
            conflict::Conflict,
            field::{Field, PasswordRejection},
            validation::Validation,
        },
        ports::inbound::register_account_use_case::RegisterAccountUseCase,
    },
    infrastructure::http::{
        codes, requests::sign_up::SignUpRequest, responses::signed_up::SignedUpResponse,
        unexpected::unexpected,
    },
};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use shared::{Failure, Fault};
use std::sync::Arc;

/// `POST /auth/register`.
pub async fn register(
    State(use_case): State<Arc<dyn RegisterAccountUseCase>>,
    Json(request): Json<SignUpRequest>,
) -> Response {
    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match use_case
        .execute(RegisterAccountCommand::from(request))
        .await
    {
        Ok(result) => (StatusCode::CREATED, Json(SignedUpResponse::from(result))).into_response(),
        Err(Failure::Expected(error)) => match error {
            RegisterAccountError::Validation(leaf) => validation(leaf),
            RegisterAccountError::Conflict(leaf) => conflict(leaf),
        },
        Err(Failure::Unexpected(fault)) => unexpected(&fault),
    }
}

/// One helper per leaf (ERR-4). One code per field, and per reason when the
/// field carries one, with no wildcard: a new field or password reason does
/// not compile until it has its code. A field this use case does not emit
/// (`Code`) is a bug, not a client error: tree B.
fn validation(leaf: Validation) -> Response {
    let (code, message) = match leaf.field {
        Field::Password(PasswordRejection::TooShort) => (
            codes::IAM_PASSWORD_TOO_SHORT,
            codes::IAM_PASSWORD_TOO_SHORT_MESSAGE,
        ),
        Field::Username => (
            codes::IAM_INVALID_USERNAME,
            codes::IAM_INVALID_USERNAME_MESSAGE,
        ),
        Field::Email => (codes::IAM_INVALID_EMAIL, codes::IAM_INVALID_EMAIL_MESSAGE),
        field @ Field::Code => {
            return unexpected(&unmapped("validation field", &format!("{field:?}")));
        }
    };
    error(StatusCode::BAD_REQUEST, code, message)
}

/// A resource the handler does not emit is a bug, not a client error: tree B.
fn conflict(leaf: Conflict) -> Response {
    let (code, message) = match leaf.resource {
        "email" => (
            codes::IAM_ACCOUNT_EMAIL_ALREADY_EXISTS,
            codes::IAM_ACCOUNT_EMAIL_ALREADY_EXISTS_MESSAGE,
        ),
        "username" => (
            codes::IAM_ACCOUNT_USERNAME_ALREADY_EXISTS,
            codes::IAM_ACCOUNT_USERNAME_ALREADY_EXISTS_MESSAGE,
        ),
        resource => return unexpected(&unmapped("conflict resource", resource)),
    };
    error(StatusCode::CONFLICT, code, message)
}

fn unmapped(kind: &str, name: &str) -> Fault {
    Fault::new(format!("register: unmapped {kind} `{name}`"))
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
    use super::*;
    use crate::{
        application::{commands::register_account::RegisterAccountResponse, testing::block_on},
        infrastructure::http::testing::{D7_BODY, body_of},
    };
    use shared::BoxFuture;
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
        let use_case: Arc<dyn RegisterAccountUseCase> =
            Arc::new(StubRegisterAccountUseCase(outcome));
        let request = SignUpRequest {
            username: "ana".to_string(),
            email: "ana@example.com".to_string(),
            password: "s3cret-password".to_string(),
        };
        block_on(register(State(use_case), Json(request)))
    }

    #[test]
    fn a_fault_returns_500_with_the_d7_body() {
        let response = respond(|| Failure::Unexpected(Fault::new("db.internal:5432 refused")));

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_of(response), D7_BODY);
    }

    #[test]
    fn a_code_validation_is_not_emitted_by_register_and_returns_500() {
        let response = respond(|| Failure::expected(Validation { field: Field::Code }));

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_of(response), D7_BODY);
    }

    #[test]
    fn an_unmapped_conflict_resource_returns_500() {
        let response = respond(|| Failure::expected(Conflict { resource: "phone" }));

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_of(response), D7_BODY);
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
                    field: Field::Password(PasswordRejection::TooShort),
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
                    field: Field::Username,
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
                    field: Field::Email,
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
            respond(|| Failure::expected(Conflict { resource: "email" })),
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
                    resource: "username",
                })
            }),
            StatusCode::CONFLICT,
            "IAM_ACCOUNT_USERNAME_ALREADY_EXISTS",
            "This username is already in use.",
        );
    }
}
