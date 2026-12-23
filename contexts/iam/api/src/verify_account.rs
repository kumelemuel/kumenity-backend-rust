use super::{codes, requests::verify::VerifyAccountHttpRequest};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use edge_http::{Problem, unexpected};
use iam_application::{
    commands::verify_account::{
        VerifyAccountCommand, VerifyAccountError, VerifyAccountField, VerifyAccountResource,
        VerifyAccountResponse,
    },
    errors::{
        already_verified::AlreadyVerified, code_expired::CodeExpired,
        invalid_verification::InvalidVerification, not_found::NotFound, validation::Validation,
    },
    ports::inbound::verify_account_use_case::VerifyAccountUseCase,
};
use kernel::{Failure, FaultReporter};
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
            VerifyAccountError::CodeExpired(leaf) => code_expired(leaf),
            VerifyAccountError::AlreadyVerified(leaf) => already_verified(leaf),
        },
        Err(Failure::Unexpected(fault)) => unexpected(&fault, faults.as_ref())
            .with_code(codes::INTERNAL_ERROR)
            .into_response(),
    }
}

/// One helper per leaf (ERR-4), naming every variant, with no wildcard.
fn not_found(leaf: NotFound<VerifyAccountResource>) -> Response {
    match leaf.resource {
        VerifyAccountResource::Account => Problem::not_found(codes::IAM_ACCOUNT_NOT_FOUND_MESSAGE)
            .with_code(codes::IAM_ACCOUNT_NOT_FOUND)
            .into_response(),
    }
}

fn validation(leaf: Validation<VerifyAccountField>) -> Response {
    match leaf.field {
        VerifyAccountField::Code => Problem::validation(codes::IAM_INVALID_CODE_VALIDATION_MESSAGE)
            .with_code(codes::IAM_INVALID_CODE_VALIDATION)
            .into_response(),
    }
}

fn invalid_verification(_leaf: InvalidVerification) -> Response {
    Problem::validation(codes::IAM_ACCOUNT_INVALID_VERIFICATION_MESSAGE)
        .with_code(codes::IAM_ACCOUNT_INVALID_VERIFICATION)
        .into_response()
}

/// D29: the code expired or ran out of attempts, the same answer for both.
/// The client asks for a new one (`/auth/verification-code/resend`).
fn code_expired(_leaf: CodeExpired) -> Response {
    Problem::validation(codes::IAM_VERIFICATION_CODE_EXPIRED_MESSAGE)
        .with_code(codes::IAM_VERIFICATION_CODE_EXPIRED)
        .into_response()
}

/// D21: the account was already verified; a wrong code stays a 400.
fn already_verified(_leaf: AlreadyVerified) -> Response {
    Problem::conflict(codes::IAM_ACCOUNT_ALREADY_VERIFIED_MESSAGE)
        .with_code(codes::IAM_ACCOUNT_ALREADY_VERIFIED)
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{
            SpyFaultReporterAdapter, assert_problem, assert_unexpected_problem, body_of,
        },
        *,
    };
    use iam_application::testing::block_on;
    use kernel::{BoxFuture, Fault};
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

    #[test]
    fn a_verified_account_returns_200_with_a_null_body() {
        let response = respond(|| Ok(VerifyAccountResponse));

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_of(response), "null");
    }

    #[test]
    fn a_fault_returns_500_with_the_unexpected_problem() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = respond_reporting_to(
            || Err(Failure::Unexpected(Fault::new("db.internal:5432 refused"))),
            faults.clone(),
        );

        assert_unexpected_problem(response);
        assert_eq!(
            faults.reported(),
            vec!["db.internal:5432 refused".to_string()]
        );
    }

    #[test]
    fn an_account_not_found_returns_404_iam_account_not_found() {
        assert_problem(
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
        assert_problem(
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

    /// D21: an account already verified is a 409, not the 400 of a wrong
    /// code.
    #[test]
    fn an_already_verified_account_returns_409_iam_account_already_verified() {
        assert_problem(
            respond(|| Err(Failure::expected(AlreadyVerified))),
            StatusCode::CONFLICT,
            "IAM_ACCOUNT_ALREADY_VERIFIED",
            "This account is already verified.",
        );
    }

    /// D29: an expired or spent code, the same 400 for both.
    #[test]
    fn a_code_expired_returns_400_iam_verification_code_expired() {
        assert_problem(
            respond(|| Err(Failure::expected(CodeExpired))),
            StatusCode::BAD_REQUEST,
            "IAM_VERIFICATION_CODE_EXPIRED",
            "The verification code has expired. Please request a new one.",
        );
    }

    #[test]
    fn an_invalid_verification_returns_400_iam_account_invalid_verification() {
        assert_problem(
            respond(|| Err(Failure::expected(InvalidVerification))),
            StatusCode::BAD_REQUEST,
            "IAM_ACCOUNT_INVALID_VERIFICATION",
            "Verification process is invalid.",
        );
    }
}
