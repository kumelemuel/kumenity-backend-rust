use super::{
    codes,
    rate_limits::{RateLimiting, fault, text_key},
    requests::sign_in::AuthenticateAccountHttpRequest,
    responses::signed_in::AuthenticateAccountHttpResponse,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use bizmoune_application::{
    commands::authenticate_account::{AuthenticateAccountCommand, AuthenticateAccountError},
    errors::{authentication_not_allowed::AuthenticationNotAllowed, sign_in_failed::SignInFailed},
    ports::inbound::authenticate_account_use_case::AuthenticateAccountUseCase,
};
use edge_http::{ConnectionAddress, Problem, RateLimit};
use kernel::{Failure, FaultReporter};
use std::sync::Arc;

/// The limits of authenticate (D31): by IP, and by identifier from each IP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthenticateAccountLimits {
    pub per_ip: RateLimit,
    pub per_identifier: RateLimit,
}

/// What `authenticate` needs: its use case, the reporter of tree B and its
/// limits.
#[derive(Clone)]
pub struct AuthenticateAccountState {
    pub use_case: Arc<dyn AuthenticateAccountUseCase>,
    pub faults: Arc<dyn FaultReporter>,
    pub rate_limiting: RateLimiting,
    pub limits: AuthenticateAccountLimits,
}

/// `POST /auth/authenticate`.
///
/// The limits go first: by IP, then by identifier from that IP (#101: the
/// same username from another IP has its own counter, so nobody can lock an
/// account out from elsewhere). The identifier counts as the lookup compares
/// it (`lookup_key`, D10, D13 b), so another casing of the same username
/// does not get a fresh limit.
pub async fn authenticate(
    State(state): State<AuthenticateAccountState>,
    connection: ConnectionAddress,
    headers: HeaderMap,
    Json(request): Json<AuthenticateAccountHttpRequest>,
) -> Response {
    let command = AuthenticateAccountCommand::from(request);
    if let Some(refused) = state
        .rate_limiting
        .refuse(
            "authenticate",
            (&headers, connection),
            state.limits.per_ip,
            |ip| {
                vec![(
                    format!(
                        "identity:authenticate:identifier:{ip}:{}",
                        text_key(&command.lookup_key())
                    ),
                    state.limits.per_identifier,
                )]
            },
            state.faults.as_ref(),
        )
        .await
    {
        return refused;
    }

    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match state.use_case.execute(command).await {
        Ok(response) => (
            StatusCode::OK,
            Json(AuthenticateAccountHttpResponse::from(response)),
        )
            .into_response(),
        Err(Failure::Expected(error)) => match error {
            AuthenticateAccountError::SignInFailed(leaf) => sign_in_failed(leaf),
            AuthenticateAccountError::AuthenticationNotAllowed(leaf) => {
                authentication_not_allowed(leaf)
            }
        },
        Err(Failure::Unexpected(error)) => fault(&error, state.faults.as_ref()),
    }
}

/// One helper per leaf (ERR-4).
fn sign_in_failed(_leaf: SignInFailed) -> Response {
    Problem::unauthorized()
        .with_detail(codes::IDENTITY_LOGIN_FAILED_MESSAGE)
        .with_code(codes::IDENTITY_LOGIN_FAILED)
        .into_response()
}

fn authentication_not_allowed(_leaf: AuthenticationNotAllowed) -> Response {
    Problem::unauthorized()
        .with_detail(codes::IDENTITY_CANNOT_AUTHENTICATE_MESSAGE)
        .with_code(codes::IDENTITY_CANNOT_AUTHENTICATE)
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{
            SpyFaultReporterAdapter, assert_problem, assert_rate_limited,
            assert_unexpected_problem, body_of, failing_limiting, limiting, max, peer,
            recording_limiting,
        },
        *,
    };
    use bizmoune_application::{
        commands::authenticate_account::AuthenticateAccountResponse, testing::block_on,
    };
    use kernel::{BoxFuture, Fault};
    use std::{
        future::ready,
        sync::atomic::{AtomicUsize, Ordering},
    };

    type Outcome = Result<AuthenticateAccountResponse, Failure<AuthenticateAccountError>>;

    /// Answers the same outcome and counts its calls.
    struct SpyAuthenticateAccountUseCase(fn() -> Outcome, AtomicUsize);

    impl AuthenticateAccountUseCase for SpyAuthenticateAccountUseCase {
        fn execute(&self, _command: AuthenticateAccountCommand) -> BoxFuture<'_, Outcome> {
            self.1.fetch_add(1, Ordering::SeqCst);
            Box::pin(ready((self.0)()))
        }
    }

    struct Endpoint {
        state: AuthenticateAccountState,
        use_case: Arc<SpyAuthenticateAccountUseCase>,
        faults: Arc<SpyFaultReporterAdapter>,
    }

    /// Only the limit under test bites.
    fn generous() -> AuthenticateAccountLimits {
        AuthenticateAccountLimits {
            per_ip: RateLimit::per_minute(max(1000)),
            per_identifier: RateLimit::per_minute(max(1000)),
        }
    }

    fn endpoint(outcome: fn() -> Outcome, limits: AuthenticateAccountLimits) -> Endpoint {
        let use_case = Arc::new(SpyAuthenticateAccountUseCase(outcome, AtomicUsize::new(0)));
        let faults = Arc::new(SpyFaultReporterAdapter::default());
        Endpoint {
            state: AuthenticateAccountState {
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
        fn post(&self, username: &str) -> Response {
            self.post_from(peer(1), username)
        }

        fn post_from(&self, connection: ConnectionAddress, username: &str) -> Response {
            let request = AuthenticateAccountHttpRequest {
                username: username.to_string(),
                password: "s3cret-password".to_string(),
            };
            block_on(authenticate(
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
        endpoint(outcome, generous()).post("ana")
    }

    fn respond_reporting_to(
        outcome: fn() -> Outcome,
        faults: Arc<SpyFaultReporterAdapter>,
    ) -> Response {
        let mut endpoint = endpoint(outcome, generous());
        endpoint.state.faults = faults;
        endpoint.post("ana")
    }

    fn sign_in_failed() -> Outcome {
        Err(Failure::expected(SignInFailed))
    }

    /// D31: 10 per minute per IP, whatever the identifier. Over it, 429
    /// without reaching the use case; another IP has its own limit.
    #[test]
    fn authenticate_is_limited_per_ip_across_identifiers() {
        let endpoint = endpoint(
            sign_in_failed,
            AuthenticateAccountLimits {
                per_ip: RateLimit::per_minute(max(2)),
                ..generous()
            },
        );
        endpoint.post("ana");
        endpoint.post("bob");

        assert_rate_limited(endpoint.post("carla"), "60");
        assert_eq!(endpoint.calls(), 2);
        let from_another_ip = endpoint.post_from(peer(2), "carla");
        assert_eq!(from_another_ip.status(), StatusCode::UNAUTHORIZED);
    }

    /// D31, with the key of #101: 5 per minute per identifier from each IP.
    /// Another casing or surrounding spaces is the same username, so it
    /// shares the limit. Another username is not limited.
    #[test]
    fn authenticate_is_limited_per_identifier_and_ip_across_casings() {
        let endpoint = endpoint(
            sign_in_failed,
            AuthenticateAccountLimits {
                per_identifier: RateLimit::per_minute(max(2)),
                ..generous()
            },
        );
        endpoint.post("ana");
        endpoint.post("ANA");

        assert_rate_limited(endpoint.post(" Ana "), "60");
        assert_eq!(endpoint.calls(), 2);
        assert_eq!(endpoint.post("bob").status(), StatusCode::UNAUTHORIZED);
    }

    /// The same username from two IPs has two counters: spending the limit
    /// from one IP does not lock the other one out.
    #[test]
    fn the_same_identifier_from_another_ip_has_its_own_limit() {
        let endpoint = endpoint(
            sign_in_failed,
            AuthenticateAccountLimits {
                per_identifier: RateLimit::per_minute(max(2)),
                ..generous()
            },
        );
        endpoint.post_from(peer(1), "ana");
        endpoint.post_from(peer(1), "ana");
        assert_rate_limited(endpoint.post_from(peer(1), "ana"), "60");

        let from_another_ip = endpoint.post_from(peer(2), "ana");

        assert_eq!(from_another_ip.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(endpoint.calls(), 3);
    }

    /// An identifier that is not a valid username counts by its trimmed
    /// text in lowercase: spaces inside it or another casing do not dodge
    /// the limit.
    #[test]
    fn an_invalid_identifier_is_limited_by_its_trimmed_lowercase_text() {
        let endpoint = endpoint(
            sign_in_failed,
            AuthenticateAccountLimits {
                per_identifier: RateLimit::per_minute(max(1)),
                ..generous()
            },
        );
        endpoint.post("Ana Doe");

        assert_rate_limited(endpoint.post("  ana doe "), "60");
        assert_eq!(endpoint.calls(), 1);
    }

    /// The IP goes first: a request limited by IP does not touch the
    /// identifier's counter.
    #[test]
    fn a_request_limited_by_ip_does_not_count_for_the_identifier() {
        let endpoint = endpoint(
            sign_in_failed,
            AuthenticateAccountLimits {
                per_ip: RateLimit::per_minute(max(1)),
                per_identifier: RateLimit::per_minute(max(1)),
            },
        );
        endpoint.post("ana");
        endpoint.post("bob");

        let response = endpoint.post_from(peer(9), "bob");

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }

    /// A limiter that fails never lets the request through unlimited.
    #[test]
    fn a_failing_rate_limiter_returns_500_and_reports_it() {
        let mut endpoint = endpoint(sign_in_failed, generous());
        endpoint.state.rate_limiting = failing_limiting();

        assert_unexpected_problem(endpoint.post("ana"));
        assert_eq!(
            endpoint.faults.reported(),
            vec!["fake rate limiter outage".to_string()]
        );
        assert_eq!(endpoint.calls(), 0);
    }

    /// Without the connection address there is no IP to limit: the 500.
    #[test]
    fn without_a_connection_address_returns_500_and_reports_it() {
        let endpoint = endpoint(sign_in_failed, generous());

        assert_unexpected_problem(endpoint.post_from(ConnectionAddress(None), "ana"));
        assert_eq!(endpoint.faults.reported().len(), 1);
        assert_eq!(endpoint.calls(), 0);
    }

    #[test]
    fn an_authenticated_account_returns_200_with_the_token() {
        let response = respond(|| {
            Ok(AuthenticateAccountResponse {
                token: "header.payload.signature".to_string(),
            })
        });

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_of(response), r#"{"token":"header.payload.signature"}"#);
    }

    #[test]
    fn a_fault_returns_500_with_the_unexpected_problem() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = respond_reporting_to(
            || Err(Failure::Unexpected(Fault::new("jwt: clock overflow"))),
            faults.clone(),
        );

        assert_unexpected_problem(response);
        assert_eq!(faults.reported(), vec!["jwt: clock overflow".to_string()]);
    }

    #[test]
    fn a_sign_in_failed_returns_401_identity_login_failed() {
        assert_problem(
            respond(sign_in_failed),
            StatusCode::UNAUTHORIZED,
            "IDENTITY_LOGIN_FAILED",
            "The username or password is incorrect.",
        );
    }

    #[test]
    fn an_authentication_not_allowed_returns_401_identity_cannot_authenticate() {
        assert_problem(
            respond(|| Err(Failure::expected(AuthenticationNotAllowed))),
            StatusCode::UNAUTHORIZED,
            "IDENTITY_CANNOT_AUTHENTICATE",
            "This account is not allowed to sign in at the moment.",
        );
    }

    /// D42: the keys of the limits start with `identity:`, by IP and then by
    /// identifier from that IP, each one with its own limit.
    #[test]
    fn the_keys_of_the_limits_start_with_identity() {
        let limits = AuthenticateAccountLimits {
            per_ip: RateLimit::per_minute(max(10)),
            per_identifier: RateLimit::per_minute(max(5)),
        };
        let (rate_limiting, spy) = recording_limiting();
        let mut endpoint = endpoint(sign_in_failed, limits);
        endpoint.state.rate_limiting = rate_limiting;

        endpoint.post("Ana");

        assert_eq!(
            spy.attempts(),
            [
                (
                    "identity:authenticate:ip:192.0.2.1".to_string(),
                    limits.per_ip
                ),
                (
                    format!(
                        "identity:authenticate:identifier:192.0.2.1:{}",
                        text_key("ana")
                    ),
                    limits.per_identifier
                ),
            ]
        );
    }
}
