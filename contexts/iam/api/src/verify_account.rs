use super::{
    api_error_http_response::ApiErrorHttpResponse, codes,
    requests::verify::VerifyAccountHttpRequest, unexpected::unexpected,
};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_application::{
    commands::verify_account::{
        VerifyAccountCommand, VerifyAccountError, VerifyAccountField, VerifyAccountResource,
        VerifyAccountResponse,
    },
    errors::{
        invalid_verification::InvalidVerification, not_found::NotFound, validation::Validation,
    },
    ports::inbound::verify_account_use_case::VerifyAccountUseCase,
};
use shared::{Failure, FaultReporter};
use std::sync::Arc;

/// `POST /auth/verify`.
pub async fn verify(
    State((use_case, faults)): State<(Arc<dyn VerifyAccountUseCase>, Arc<dyn FaultReporter>)>,
    Json(request): Json<VerifyAccountHttpRequest>,
) -> Response {
    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match use_case.execute(VerifyAccountCommand::from(request)).await {
        // Today's body for a success: `null`. The response is not
        // serialized (D11).
        Ok(VerifyAccountResponse) => (StatusCode::OK, Json(())).into_response(),
        Err(Failure::Expected(error)) => match error {
            VerifyAccountError::NotFound(leaf) => not_found(leaf),
            VerifyAccountError::Validation(leaf) => validation(leaf),
            VerifyAccountError::InvalidVerification(leaf) => invalid_verification(leaf),
        },
        Err(Failure::Unexpected(fault)) => unexpected(&fault, faults.as_ref()),
    }
}

/// One helper per leaf (ERR-4), naming every variant, with no wildcard.
fn not_found(leaf: NotFound<VerifyAccountResource>) -> Response {
    match leaf.resource {
        VerifyAccountResource::Account => error(
            StatusCode::NOT_FOUND,
            codes::IAM_ACCOUNT_NOT_FOUND,
            codes::IAM_ACCOUNT_NOT_FOUND_MESSAGE,
        ),
    }
}

fn validation(leaf: Validation<VerifyAccountField>) -> Response {
    match leaf.field {
        VerifyAccountField::Code => error(
            StatusCode::BAD_REQUEST,
            codes::IAM_INVALID_CODE_VALIDATION,
            codes::IAM_INVALID_CODE_VALIDATION_MESSAGE,
        ),
    }
}

fn invalid_verification(_leaf: InvalidVerification) -> Response {
    error(
        StatusCode::BAD_REQUEST,
        codes::IAM_ACCOUNT_INVALID_VERIFICATION,
        codes::IAM_ACCOUNT_INVALID_VERIFICATION_MESSAGE,
    )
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
    use iam_application::testing::block_on;
    use shared::{BoxFuture, Fault};
    use std::future::ready;

    /// Always answers the same outcome.
    struct StubVerifyAccountUseCase(
        fn() -> Result<VerifyAccountResponse, Failure<VerifyAccountError>>,
    );

    impl VerifyAccountUseCase for StubVerifyAccountUseCase {
        fn execute(
            &self,
            _command: VerifyAccountCommand,
        ) -> BoxFuture<'_, Result<VerifyAccountResponse, Failure<VerifyAccountError>>> {
            Box::pin(ready((self.0)()))
        }
    }

    fn respond(
        outcome: fn() -> Result<VerifyAccountResponse, Failure<VerifyAccountError>>,
    ) -> Response {
        respond_reporting_to(outcome, Arc::new(SpyFaultReporterAdapter::default()))
    }

    fn respond_reporting_to(
        outcome: fn() -> Result<VerifyAccountResponse, Failure<VerifyAccountError>>,
        faults: Arc<SpyFaultReporterAdapter>,
    ) -> Response {
        let use_case: Arc<dyn VerifyAccountUseCase> = Arc::new(StubVerifyAccountUseCase(outcome));
        let request = VerifyAccountHttpRequest {
            email: "ana@example.com".to_string(),
            validation_code: 123_456,
        };
        block_on(verify(State((use_case, faults)), Json(request)))
    }

    fn assert_body(response: Response, status: StatusCode, code: &str, message: &str) {
        assert_eq!(response.status(), status);
        assert_eq!(
            body_of(response),
            format!(r#"{{"code":"{code}","message":"{message}"}}"#)
        );
    }

    #[test]
    fn a_verified_account_returns_200_with_a_null_body() {
        let response = respond(|| Ok(VerifyAccountResponse));

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_of(response), "null");
    }

    #[test]
    fn a_fault_returns_500_with_the_d7_body() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = respond_reporting_to(
            || Err(Failure::Unexpected(Fault::new("db.internal:5432 refused"))),
            faults.clone(),
        );

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_of(response), D7_BODY);
        assert_eq!(
            faults.reported(),
            vec!["db.internal:5432 refused".to_string()]
        );
    }

    #[test]
    fn an_account_not_found_returns_404_iam_account_not_found() {
        assert_body(
            respond(|| {
                Err(Failure::expected(NotFound {
                    resource: VerifyAccountResource::Account,
                }))
            }),
            StatusCode::NOT_FOUND,
            "IAM_ACCOUNT_NOT_FOUND",
            "No account was found with the provided information.",
        );
    }

    #[test]
    fn a_code_validation_returns_400_iam_invalid_code_validation() {
        assert_body(
            respond(|| {
                Err(Failure::expected(Validation {
                    field: VerifyAccountField::Code,
                }))
            }),
            StatusCode::BAD_REQUEST,
            "IAM_INVALID_CODE_VALIDATION",
            "The verification code is invalid.",
        );
    }

    #[test]
    fn an_invalid_verification_returns_400_iam_account_invalid_verification() {
        assert_body(
            respond(|| Err(Failure::expected(InvalidVerification))),
            StatusCode::BAD_REQUEST,
            "IAM_ACCOUNT_INVALID_VERIFICATION",
            "Verification process is invalid.",
        );
    }
}
