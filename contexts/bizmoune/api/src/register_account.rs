use super::{
    codes,
    rate_limits::{RateLimiting, fault},
    requests::sign_up::RegisterAccountHttpRequest,
    responses::signed_up::RegisterAccountHttpResponse,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use bizmoune_application::{
    commands::register_account::{
        PasswordRejection, RegisterAccountCommand, RegisterAccountError, RegisterAccountField,
        RegisterAccountResource,
    },
    errors::{conflict::Conflict, validation::Validation},
    ports::inbound::register_account_use_case::RegisterAccountUseCase,
};
use edge_http::{ConnectionAddress, Problem, RateLimit};
use kernel::{Failure, FaultReporter};
use std::sync::Arc;

/// The limit of register (D31): by IP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegisterAccountLimits {
    pub per_ip: RateLimit,
}

/// What `register` needs: its use case, the reporter of tree B and its limit.
#[derive(Clone)]
pub struct RegisterAccountState {
    pub use_case: Arc<dyn RegisterAccountUseCase>,
    pub faults: Arc<dyn FaultReporter>,
    pub rate_limiting: RateLimiting,
    pub limits: RegisterAccountLimits,
}

/// `POST /auth/register`. The limit by IP goes first.
pub async fn register(
    State(state): State<RegisterAccountState>,
    connection: ConnectionAddress,
    headers: HeaderMap,
    Json(request): Json<RegisterAccountHttpRequest>,
) -> Response {
    if let Some(refused) = state
        .rate_limiting
        .refuse(
            "register",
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
        Err(Failure::Unexpected(error)) => fault(&error, state.faults.as_ref()),
    }
}

/// One helper per leaf (ERR-4). One code per field, and per reason when the
/// field carries one, with no wildcard: a new field or password reason does
/// not compile until it has its code.
fn validation(leaf: Validation<RegisterAccountField>) -> Response {
    let (code, message) = match leaf.field {
        RegisterAccountField::Password(PasswordRejection::TooShort) => (
            codes::IDENTITY_PASSWORD_TOO_SHORT,
            codes::IDENTITY_PASSWORD_TOO_SHORT_MESSAGE,
        ),
        RegisterAccountField::Username => (
            codes::IDENTITY_INVALID_USERNAME,
            codes::IDENTITY_INVALID_USERNAME_MESSAGE,
        ),
        RegisterAccountField::Email => (
            codes::IDENTITY_INVALID_EMAIL,
            codes::IDENTITY_INVALID_EMAIL_MESSAGE,
        ),
    };
    Problem::validation(message).with_code(code).into_response()
}

fn conflict(leaf: Conflict<RegisterAccountResource>) -> Response {
    let (code, message) = match leaf.resource {
        RegisterAccountResource::Email => (
            codes::IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS,
            codes::IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS_MESSAGE,
        ),
        RegisterAccountResource::Username => (
            codes::IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS,
            codes::IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS_MESSAGE,
        ),
    };
    Problem::conflict(message).with_code(code).into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{
            SpyFaultReporterAdapter, assert_problem, assert_rate_limited,
            assert_unexpected_problem, failing_limiting, limiting, max, peer,
        },
        *,
    };
    use bizmoune_application::{
        commands::register_account::RegisterAccountResponse, testing::block_on,
    };
    use kernel::{BoxFuture, Fault};
    use std::{
        future::ready,
        sync::atomic::{AtomicUsize, Ordering},
    };

    /// Answers the same failure and counts its calls.
    struct SpyRegisterAccountUseCase(fn() -> Failure<RegisterAccountError>, AtomicUsize);

    impl RegisterAccountUseCase for SpyRegisterAccountUseCase {
        fn execute(
            &self,
            _command: RegisterAccountCommand,
        ) -> BoxFuture<'_, Result<RegisterAccountResponse, Failure<RegisterAccountError>>> {
            self.1.fetch_add(1, Ordering::SeqCst);
            Box::pin(ready(Err((self.0)())))
        }
    }

    struct Endpoint {
        state: RegisterAccountState,
        use_case: Arc<SpyRegisterAccountUseCase>,
        faults: Arc<SpyFaultReporterAdapter>,
    }

    /// Only the limit under test bites.
    fn generous() -> RegisterAccountLimits {
        RegisterAccountLimits {
            per_ip: RateLimit::per_hour(max(1000)),
        }
    }

    fn endpoint(
        outcome: fn() -> Failure<RegisterAccountError>,
        limits: RegisterAccountLimits,
    ) -> Endpoint {
        let use_case = Arc::new(SpyRegisterAccountUseCase(outcome, AtomicUsize::new(0)));
        let faults = Arc::new(SpyFaultReporterAdapter::default());
        Endpoint {
            state: RegisterAccountState {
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
            let request = RegisterAccountHttpRequest {
                username: "ana".to_string(),
                email: "ana@example.com".to_string(),
                password: "s3cret-password".to_string(),
            };
            block_on(register(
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

    fn respond(outcome: fn() -> Failure<RegisterAccountError>) -> Response {
        endpoint(outcome, generous()).post_from(peer(1))
    }

    fn respond_reporting_to(
        outcome: fn() -> Failure<RegisterAccountError>,
        faults: Arc<SpyFaultReporterAdapter>,
    ) -> Response {
        let mut endpoint = endpoint(outcome, generous());
        endpoint.state.faults = faults;
        endpoint.post_from(peer(1))
    }

    fn taken() -> Failure<RegisterAccountError> {
        Failure::expected(Conflict {
            resource: RegisterAccountResource::Email,
        })
    }

    /// D31: 5 per hour per IP. Over it, 429 without reaching the use case;
    /// another IP has its own limit.
    #[test]
    fn register_is_limited_per_ip() {
        let endpoint = endpoint(
            taken,
            RegisterAccountLimits {
                per_ip: RateLimit::per_hour(max(2)),
            },
        );
        endpoint.post_from(peer(1));
        endpoint.post_from(peer(1));

        assert_rate_limited(endpoint.post_from(peer(1)), "3600");
        assert_eq!(endpoint.calls(), 2);
        assert_eq!(endpoint.post_from(peer(2)).status(), StatusCode::CONFLICT);
    }

    /// A limiter that fails never lets the request through unlimited.
    #[test]
    fn a_failing_rate_limiter_returns_500_and_reports_it() {
        let mut endpoint = endpoint(taken, generous());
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
        let endpoint = endpoint(taken, generous());

        assert_unexpected_problem(endpoint.post_from(ConnectionAddress(None)));
        assert_eq!(endpoint.faults.reported().len(), 1);
        assert_eq!(endpoint.calls(), 0);
    }

    #[test]
    fn a_fault_returns_500_with_the_unexpected_problem() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = respond_reporting_to(
            || Failure::Unexpected(Fault::new("db.internal:5432 refused")),
            faults.clone(),
        );

        assert_unexpected_problem(response);
        assert_eq!(
            faults.reported(),
            vec!["db.internal:5432 refused".to_string()]
        );
    }

    #[test]
    fn a_password_validation_returns_400_identity_password_too_short() {
        assert_problem(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterAccountField::Password(PasswordRejection::TooShort),
                })
            }),
            StatusCode::BAD_REQUEST,
            "IDENTITY_PASSWORD_TOO_SHORT",
            "Password must be at least 8 characters long.",
        );
    }

    #[test]
    fn a_username_validation_returns_400_identity_invalid_username() {
        assert_problem(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterAccountField::Username,
                })
            }),
            StatusCode::BAD_REQUEST,
            "IDENTITY_INVALID_USERNAME",
            "Please enter a valid username.",
        );
    }

    #[test]
    fn an_email_validation_returns_400_identity_invalid_email() {
        assert_problem(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterAccountField::Email,
                })
            }),
            StatusCode::BAD_REQUEST,
            "IDENTITY_INVALID_EMAIL",
            "Please enter a valid email address.",
        );
    }

    #[test]
    fn an_email_conflict_returns_409_identity_account_email_already_exists() {
        assert_problem(
            respond(|| {
                Failure::expected(Conflict {
                    resource: RegisterAccountResource::Email,
                })
            }),
            StatusCode::CONFLICT,
            "IDENTITY_ACCOUNT_EMAIL_ALREADY_EXISTS",
            "This email is already in use.",
        );
    }

    #[test]
    fn a_username_conflict_returns_409_identity_account_username_already_exists() {
        assert_problem(
            respond(|| {
                Failure::expected(Conflict {
                    resource: RegisterAccountResource::Username,
                })
            }),
            StatusCode::CONFLICT,
            "IDENTITY_ACCOUNT_USERNAME_ALREADY_EXISTS",
            "This username is already in use.",
        );
    }
}
