use super::{
    codes,
    rate_limits::{RateLimiting, fault},
    requests::verify::VerifyAccountHttpRequest,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use bizmoune_application::{
    commands::verify_account::{
        VerifyAccountCommand, VerifyAccountError, VerifyAccountField, VerifyAccountResource,
        VerifyAccountResponse,
    },
    errors::{
        already_verified::AlreadyVerified, code_expired::CodeExpired, not_found::NotFound,
        validation::Validation, wrong_verification_code::WrongVerificationCode,
    },
    ports::inbound::verify_account_use_case::VerifyAccountUseCase,
};
use edge_http::{ConnectionAddress, Problem, RateLimit};
use kernel::{Failure, FaultReporter};
use std::sync::Arc;

/// The limit of verify (D30, D31): by IP. By account, the 5 attempts per
/// code of D25 already apply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VerifyAccountLimits {
    pub per_ip: RateLimit,
}

/// What `verify` needs: its use case, the reporter of tree B and its limit.
#[derive(Clone)]
pub struct VerifyAccountState {
    pub use_case: Arc<dyn VerifyAccountUseCase>,
    pub faults: Arc<dyn FaultReporter>,
    pub rate_limiting: RateLimiting,
    pub limits: VerifyAccountLimits,
}

/// `POST /auth/verify`. The limit by IP goes first: a request over it does
/// not spend an attempt of the code.
pub async fn verify(
    State(state): State<VerifyAccountState>,
    connection: ConnectionAddress,
    headers: HeaderMap,
    Json(request): Json<VerifyAccountHttpRequest>,
) -> Response {
    if let Some(refused) = state
        .rate_limiting
        .refuse(
            "verify",
            (&headers, connection),
            state.limits.per_ip,
            |_| Vec::new(),
            state.faults.as_ref(),
        )
        .await
    {
        return refused;
    }

    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match state
        .use_case
        .execute(VerifyAccountCommand::from(request))
        .await
    {
        // Today's body for a success: `null`. The response is not
        // serialized (D11).
        Ok(VerifyAccountResponse) => (StatusCode::OK, Json(())).into_response(),
        Err(Failure::Expected(error)) => match error {
            VerifyAccountError::NotFound(leaf) => not_found(leaf),
            VerifyAccountError::Validation(leaf) => validation(leaf),
            VerifyAccountError::WrongVerificationCode(leaf) => wrong_verification_code(leaf),
            VerifyAccountError::CodeExpired(leaf) => code_expired(leaf),
            VerifyAccountError::AlreadyVerified(leaf) => already_verified(leaf),
        },
        Err(Failure::Unexpected(error)) => fault(&error, state.faults.as_ref()),
    }
}

/// One helper per leaf (ERR-4), naming every variant, with no wildcard.
fn not_found(leaf: NotFound<VerifyAccountResource>) -> Response {
    match leaf.resource {
        VerifyAccountResource::Account => {
            Problem::not_found(codes::IDENTITY_ACCOUNT_NOT_FOUND_MESSAGE)
                .with_code(codes::IDENTITY_ACCOUNT_NOT_FOUND)
                .into_response()
        }
    }
}

fn validation(leaf: Validation<VerifyAccountField>) -> Response {
    match leaf.field {
        VerifyAccountField::Code => {
            Problem::validation(codes::IDENTITY_INVALID_CODE_VALIDATION_MESSAGE)
                .with_code(codes::IDENTITY_INVALID_CODE_VALIDATION)
                .into_response()
        }
    }
}

fn wrong_verification_code(_leaf: WrongVerificationCode) -> Response {
    Problem::validation(codes::IDENTITY_WRONG_VERIFICATION_CODE_MESSAGE)
        .with_code(codes::IDENTITY_WRONG_VERIFICATION_CODE)
        .into_response()
}

/// D29: the code expired or ran out of attempts, the same answer for both.
/// The client asks for a new one (`/auth/verification-code/resend`).
fn code_expired(_leaf: CodeExpired) -> Response {
    Problem::validation(codes::IDENTITY_VERIFICATION_CODE_EXPIRED_MESSAGE)
        .with_code(codes::IDENTITY_VERIFICATION_CODE_EXPIRED)
        .into_response()
}

/// D21: the account was already verified; a wrong code stays a 400.
fn already_verified(_leaf: AlreadyVerified) -> Response {
    Problem::conflict(codes::IDENTITY_ACCOUNT_ALREADY_VERIFIED_MESSAGE)
        .with_code(codes::IDENTITY_ACCOUNT_ALREADY_VERIFIED)
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{
            SpyFaultReporterAdapter, assert_problem, assert_rate_limited,
            assert_unexpected_problem, body_of, failing_limiting, limiting, max, peer,
        },
        *,
    };
    use bizmoune_application::testing::block_on;
    use kernel::{BoxFuture, Fault};
    use std::{
        future::ready,
        sync::atomic::{AtomicUsize, Ordering},
    };

    type Outcome = Result<VerifyAccountResponse, Failure<VerifyAccountError>>;

    /// Answers the same outcome and counts its calls.
    struct SpyVerifyAccountUseCase(fn() -> Outcome, AtomicUsize);

    impl VerifyAccountUseCase for SpyVerifyAccountUseCase {
        fn execute(&self, _command: VerifyAccountCommand) -> BoxFuture<'_, Outcome> {
            self.1.fetch_add(1, Ordering::SeqCst);
            Box::pin(ready((self.0)()))
        }
    }

    struct Endpoint {
        state: VerifyAccountState,
        use_case: Arc<SpyVerifyAccountUseCase>,
        faults: Arc<SpyFaultReporterAdapter>,
    }

    /// Only the limit under test bites.
    fn generous() -> VerifyAccountLimits {
        VerifyAccountLimits {
            per_ip: RateLimit::per_minute(max(1000)),
        }
    }

    fn endpoint(outcome: fn() -> Outcome, limits: VerifyAccountLimits) -> Endpoint {
        let use_case = Arc::new(SpyVerifyAccountUseCase(outcome, AtomicUsize::new(0)));
        let faults = Arc::new(SpyFaultReporterAdapter::default());
        Endpoint {
            state: VerifyAccountState {
                use_case: use_case.clone(),
                faults: faults.clone(),
                rate_limiting: limiting(),
                limits,
            },
            use_case,
            faults,
        }
    }

    impl Endpoint {
        fn post_from(&self, connection: ConnectionAddress) -> Response {
            let request = VerifyAccountHttpRequest {
                email: "ana@example.com".to_string(),
                validation_code: 123_456,
            };
            block_on(verify(
                State(self.state.clone()),
                connection,
                HeaderMap::new(),
                Json(request),
            ))
        }

        fn calls(&self) -> usize {
            self.use_case.1.load(Ordering::SeqCst)
        }
    }

    fn respond(outcome: fn() -> Outcome) -> Response {
        endpoint(outcome, generous()).post_from(peer(1))
    }

    fn respond_reporting_to(
        outcome: fn() -> Outcome,
        faults: Arc<SpyFaultReporterAdapter>,
    ) -> Response {
        let mut endpoint = endpoint(outcome, generous());
        endpoint.state.faults = faults;
        endpoint.post_from(peer(1))
    }

    fn verified() -> Outcome {
        Ok(VerifyAccountResponse)
    }

    /// D30, D31: 20 per minute per IP. Over it, 429 without reaching the use
    /// case (no attempt of the code is spent); another IP has its own limit.
    #[test]
    fn verify_is_limited_per_ip() {
        let endpoint = endpoint(
            verified,
            VerifyAccountLimits {
                per_ip: RateLimit::per_minute(max(2)),
            },
        );
        endpoint.post_from(peer(1));
        endpoint.post_from(peer(1));

        assert_rate_limited(endpoint.post_from(peer(1)), "60");
        assert_eq!(endpoint.calls(), 2);
        assert_eq!(endpoint.post_from(peer(2)).status(), StatusCode::OK);
    }

    /// A limiter that fails never lets the request through unlimited.
    #[test]
    fn a_failing_rate_limiter_returns_500_and_reports_it() {
        let mut endpoint = endpoint(verified, generous());
        endpoint.state.rate_limiting = failing_limiting();

        assert_unexpected_problem(endpoint.post_from(peer(1)));
        assert_eq!(
            endpoint.faults.reported(),
            vec!["fake rate limiter outage".to_string()]
        );
        assert_eq!(endpoint.calls(), 0);
    }

    /// Without the connection address there is no IP to limit: the 500.
    #[test]
    fn without_a_connection_address_returns_500_and_reports_it() {
        let endpoint = endpoint(verified, generous());

        assert_unexpected_problem(endpoint.post_from(ConnectionAddress(None)));
        assert_eq!(endpoint.faults.reported().len(), 1);
        assert_eq!(endpoint.calls(), 0);
    }

    #[test]
    fn a_verified_account_returns_200_with_a_null_body() {
        let response = respond(verified);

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
    fn an_account_not_found_returns_404_identity_account_not_found() {
        assert_problem(
            respond(|| {
                Err(Failure::expected(NotFound {
                    resource: VerifyAccountResource::Account,
                }))
            }),
            StatusCode::NOT_FOUND,
            "IDENTITY_ACCOUNT_NOT_FOUND",
            "No account was found with the provided information.",
        );
    }

    #[test]
    fn a_code_validation_returns_400_identity_invalid_code_validation() {
        assert_problem(
            respond(|| {
                Err(Failure::expected(Validation {
                    field: VerifyAccountField::Code,
                }))
            }),
            StatusCode::BAD_REQUEST,
            "IDENTITY_INVALID_CODE_VALIDATION",
            "The verification code is invalid.",
        );
    }

    /// D21: an account already verified is a 409, not the 400 of a wrong
    /// code.
    #[test]
    fn an_already_verified_account_returns_409_identity_account_already_verified() {
        assert_problem(
            respond(|| Err(Failure::expected(AlreadyVerified))),
            StatusCode::CONFLICT,
            "IDENTITY_ACCOUNT_ALREADY_VERIFIED",
            "This account is already verified.",
        );
    }

    /// D29: an expired or spent code, the same 400 for both.
    #[test]
    fn a_code_expired_returns_400_identity_verification_code_expired() {
        assert_problem(
            respond(|| Err(Failure::expected(CodeExpired))),
            StatusCode::BAD_REQUEST,
            "IDENTITY_VERIFICATION_CODE_EXPIRED",
            "The verification code has expired. Please request a new one.",
        );
    }

    #[test]
    fn a_wrong_verification_code_returns_400_identity_wrong_verification_code() {
        assert_problem(
            respond(|| Err(Failure::expected(WrongVerificationCode))),
            StatusCode::BAD_REQUEST,
            "IDENTITY_WRONG_VERIFICATION_CODE",
            "Verification process is invalid.",
        );
    }
}
