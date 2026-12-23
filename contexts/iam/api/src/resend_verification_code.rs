use super::{codes, requests::resend::ResendVerificationCodeHttpRequest};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use edge_http::{
    ClientIpSource, ConnectionAddress, Problem, RateDecision, RateLimit, RateLimiter, ip_key,
    unexpected,
};
use iam_application::{
    commands::resend_verification_code::{
        ResendVerificationCodeCommand, ResendVerificationCodeError, ResendVerificationCodeResource,
        ResendVerificationCodeResponse,
    },
    errors::{already_verified::AlreadyVerified, not_found::NotFound},
    ports::inbound::resend_verification_code_use_case::ResendVerificationCodeUseCase,
};
use kernel::{Failure, Fault, FaultReporter};
use std::sync::Arc;

/// The limits of resend (D31): by IP, and by account in two windows. The
/// composition root reads them from the environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResendVerificationCodeLimits {
    pub per_ip: RateLimit,
    pub per_account_per_minute: RateLimit,
    pub per_account_per_hour: RateLimit,
}

/// What `resend` needs: its use case, the reporter of tree B and the limits.
#[derive(Clone)]
pub struct ResendVerificationCodeState {
    pub use_case: Arc<dyn ResendVerificationCodeUseCase>,
    pub faults: Arc<dyn FaultReporter>,
    pub rate_limiter: Arc<dyn RateLimiter>,
    pub limits: ResendVerificationCodeLimits,
    pub client_ip: ClientIpSource,
}

/// `POST /auth/verification-code/resend`.
///
/// The limits go first, here and not in the handler (D31): by IP, then by
/// account per minute and per hour. An attempt that passes one limit and
/// hits the next one still counts in the first.
pub async fn resend(
    State(state): State<ResendVerificationCodeState>,
    connection: ConnectionAddress,
    headers: HeaderMap,
    Json(request): Json<ResendVerificationCodeHttpRequest>,
) -> Response {
    let Some(ip) = state.client_ip.resolve(&headers, connection) else {
        // A wiring error (the server without `ConnectInfo`): never a request
        // without its limit by IP.
        return fault(
            &Fault::new("resend: sin la dirección de la conexión, no hay IP que limitar"),
            &state,
        );
    };
    // The account as the registration stores its email (D10), so another
    // casing or spaces do not get a fresh limit.
    let account = request.email.trim().to_lowercase();
    let limits = [
        (format!("iam:resend:ip:{}", ip_key(ip)), state.limits.per_ip),
        (
            format!("iam:resend:account:minute:{account}"),
            state.limits.per_account_per_minute,
        ),
        (
            format!("iam:resend:account:hour:{account}"),
            state.limits.per_account_per_hour,
        ),
    ];
    for (key, limit) in limits {
        match state.rate_limiter.attempt(&key, limit).await {
            Ok(RateDecision::Allowed) => {}
            Ok(RateDecision::Limited { retry_after }) => return rate_limited(retry_after),
            Err(error) => return fault(&error, &state),
        }
    }

    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match state
        .use_case
        .execute(ResendVerificationCodeCommand::from(request))
        .await
    {
        // 202: the code is on its way, out of band (D23). No body.
        Ok(ResendVerificationCodeResponse) => StatusCode::ACCEPTED.into_response(),
        Err(Failure::Expected(error)) => match error {
            ResendVerificationCodeError::NotFound(leaf) => not_found(leaf),
            ResendVerificationCodeError::AlreadyVerified(leaf) => already_verified(leaf),
        },
        // Also a failed delivery: the client has to retry (D23).
        Err(Failure::Unexpected(error)) => fault(&error, &state),
    }
}

fn fault(error: &Fault, state: &ResendVerificationCodeState) -> Response {
    unexpected(error, state.faults.as_ref())
        .with_code(codes::INTERNAL_ERROR)
        .into_response()
}

/// D31: 429 with `Retry-After`.
fn rate_limited(retry_after: std::time::Duration) -> Response {
    Problem::too_many_requests(codes::IAM_RATE_LIMITED_MESSAGE, retry_after)
        .with_code(codes::IAM_RATE_LIMITED)
        .into_response()
}

/// One helper per leaf (ERR-4), naming every variant, with no wildcard. The
/// same answers as verify (D27, D21).
fn not_found(leaf: NotFound<ResendVerificationCodeResource>) -> Response {
    match leaf.resource {
        ResendVerificationCodeResource::Account => {
            Problem::not_found(codes::IAM_ACCOUNT_NOT_FOUND_MESSAGE)
                .with_code(codes::IAM_ACCOUNT_NOT_FOUND)
                .into_response()
        }
    }
}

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
    use axum::http::{HeaderValue, header::RETRY_AFTER};
    use edge_http::{InMemoryRateLimiterAdapter, testing::FakeRateLimiterAdapter};
    use iam_application::testing::block_on;
    use kernel::{BoxFuture, Clock};
    use std::{
        future::ready,
        net::{IpAddr, Ipv4Addr, SocketAddr},
        num::{NonZeroU32, NonZeroUsize},
        sync::Mutex,
        time::{Duration, SystemTime},
    };

    type Outcome = Result<ResendVerificationCodeResponse, Failure<ResendVerificationCodeError>>;

    /// Answers the same outcome and records the email of each call.
    struct SpyResendVerificationCodeUseCase {
        outcome: fn() -> Outcome,
        emails: Mutex<Vec<String>>,
    }

    impl SpyResendVerificationCodeUseCase {
        fn answering(outcome: fn() -> Outcome) -> Arc<Self> {
            Arc::new(Self {
                outcome,
                emails: Mutex::new(Vec::new()),
            })
        }

        fn emails(&self) -> Vec<String> {
            self.emails
                .lock()
                .expect("invariante: mutex sin envenenar")
                .clone()
        }
    }

    impl ResendVerificationCodeUseCase for SpyResendVerificationCodeUseCase {
        fn execute(&self, command: ResendVerificationCodeCommand) -> BoxFuture<'_, Outcome> {
            self.emails
                .lock()
                .expect("invariante: mutex sin envenenar")
                .push(command.email);
            Box::pin(ready((self.outcome)()))
        }
    }

    /// Time stands still: every attempt falls in the same window.
    struct FixedClockAdapter;

    impl Clock for FixedClockAdapter {
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
        }
    }

    fn max(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).expect("invariante: límite de prueba > 0")
    }

    /// The values of D31.
    fn d31() -> ResendVerificationCodeLimits {
        ResendVerificationCodeLimits {
            per_ip: RateLimit::per_hour(max(10)),
            per_account_per_minute: RateLimit::per_minute(max(1)),
            per_account_per_hour: RateLimit::per_hour(max(5)),
        }
    }

    /// Only the limit under test bites.
    fn generous() -> ResendVerificationCodeLimits {
        ResendVerificationCodeLimits {
            per_ip: RateLimit::per_hour(max(1000)),
            per_account_per_minute: RateLimit::per_minute(max(1000)),
            per_account_per_hour: RateLimit::per_hour(max(1000)),
        }
    }

    struct Endpoint {
        state: ResendVerificationCodeState,
        use_case: Arc<SpyResendVerificationCodeUseCase>,
        faults: Arc<SpyFaultReporterAdapter>,
    }

    fn endpoint(outcome: fn() -> Outcome, limits: ResendVerificationCodeLimits) -> Endpoint {
        endpoint_behind(outcome, limits, ClientIpSource::connection())
    }

    fn endpoint_behind(
        outcome: fn() -> Outcome,
        limits: ResendVerificationCodeLimits,
        client_ip: ClientIpSource,
    ) -> Endpoint {
        let use_case = SpyResendVerificationCodeUseCase::answering(outcome);
        let faults = Arc::new(SpyFaultReporterAdapter::default());
        Endpoint {
            state: ResendVerificationCodeState {
                use_case: use_case.clone(),
                faults: faults.clone(),
                rate_limiter: Arc::new(InMemoryRateLimiterAdapter::new(
                    Arc::new(FixedClockAdapter),
                    NonZeroUsize::new(1000).expect("invariante: 1000 > 0"),
                )),
                limits,
                client_ip,
            },
            use_case,
            faults,
        }
    }

    fn resent() -> Outcome {
        Ok(ResendVerificationCodeResponse)
    }

    fn peer(last: u8) -> ConnectionAddress {
        ConnectionAddress(Some(SocketAddr::new(
            IpAddr::V4(Ipv4Addr::new(192, 0, 2, last)),
            40_000,
        )))
    }

    impl Endpoint {
        fn post(&self, email: &str) -> Response {
            self.post_from(peer(1), HeaderMap::new(), email)
        }

        fn post_from(
            &self,
            connection: ConnectionAddress,
            headers: HeaderMap,
            email: &str,
        ) -> Response {
            block_on(resend(
                State(self.state.clone()),
                connection,
                headers,
                Json(ResendVerificationCodeHttpRequest {
                    email: email.to_string(),
                }),
            ))
        }
    }

    fn assert_rate_limited(response: Response, retry_after: &str) {
        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(response.headers()[RETRY_AFTER], retry_after);
        assert_eq!(
            body_of(response),
            r#"{"type":"/problems/too-many-requests","title":"Too many requests","status":429,"detail":"Too many requests. Please try again later.","code":"IAM_RATE_LIMITED"}"#
        );
    }

    #[test]
    fn a_resent_code_returns_202_without_a_body() {
        let endpoint = endpoint(resent, d31());

        let response = endpoint.post("ana@example.com");

        assert_eq!(response.status(), StatusCode::ACCEPTED);
        assert_eq!(body_of(response), "");
        assert_eq!(endpoint.use_case.emails(), vec!["ana@example.com"]);
    }

    /// D27: as in verify.
    #[test]
    fn an_account_not_found_returns_404_iam_account_not_found() {
        let endpoint = endpoint(
            || {
                Err(Failure::expected(NotFound {
                    resource: ResendVerificationCodeResource::Account,
                }))
            },
            d31(),
        );

        assert_problem(
            endpoint.post("ana@example.com"),
            StatusCode::NOT_FOUND,
            "IAM_ACCOUNT_NOT_FOUND",
            "No account was found with the provided information.",
        );
    }

    #[test]
    fn an_already_verified_account_returns_409_iam_account_already_verified() {
        let endpoint = endpoint(|| Err(Failure::expected(AlreadyVerified)), d31());

        assert_problem(
            endpoint.post("ana@example.com"),
            StatusCode::CONFLICT,
            "IAM_ACCOUNT_ALREADY_VERIFIED",
            "This account is already verified.",
        );
    }

    /// A failed delivery is a `Fault` of the use case: the 500, reported.
    #[test]
    fn a_fault_returns_500_with_the_unexpected_problem() {
        let endpoint = endpoint(|| Err(Failure::Unexpected(Fault::new("smtp: 421"))), d31());

        assert_unexpected_problem(endpoint.post("ana@example.com"));
        assert_eq!(endpoint.faults.reported(), vec!["smtp: 421".to_string()]);
    }

    /// D31: 1 per minute per account. The account is its email as the
    /// registration stores it, so another casing or spaces is the same one.
    #[test]
    fn a_second_resend_for_the_account_within_the_minute_returns_429() {
        let endpoint = endpoint(resent, d31());
        endpoint.post("ana@example.com");

        let response = endpoint.post_from(peer(2), HeaderMap::new(), "  Ana@Example.COM ");

        assert_rate_limited(response, "60");
        assert_eq!(endpoint.use_case.emails(), vec!["ana@example.com"]);
    }

    #[test]
    fn resend_per_account_is_limited_per_hour() {
        let endpoint = endpoint(
            resent,
            ResendVerificationCodeLimits {
                per_account_per_hour: RateLimit::per_hour(max(2)),
                ..generous()
            },
        );
        endpoint.post("ana@example.com");
        endpoint.post("ana@example.com");

        assert_rate_limited(endpoint.post("ana@example.com"), "3600");
        assert_eq!(endpoint.use_case.emails().len(), 2);
    }

    #[test]
    fn resend_is_limited_per_ip_across_accounts() {
        let endpoint = endpoint(
            resent,
            ResendVerificationCodeLimits {
                per_ip: RateLimit::per_hour(max(2)),
                ..generous()
            },
        );
        endpoint.post("a@example.com");
        endpoint.post("b@example.com");

        assert_rate_limited(endpoint.post("c@example.com"), "3600");
        let from_another_ip = endpoint.post_from(peer(9), HeaderMap::new(), "c@example.com");
        assert_eq!(from_another_ip.status(), StatusCode::ACCEPTED);
    }

    /// The IP goes first: a request limited by IP does not touch the
    /// account's counters.
    #[test]
    fn a_request_limited_by_ip_does_not_count_for_the_account() {
        let endpoint = endpoint(
            resent,
            ResendVerificationCodeLimits {
                per_ip: RateLimit::per_hour(max(1)),
                per_account_per_minute: RateLimit::per_minute(max(1)),
                ..generous()
            },
        );
        endpoint.post("a@example.com");
        endpoint.post("b@example.com");

        let response = endpoint.post_from(peer(9), HeaderMap::new(), "b@example.com");

        assert_eq!(response.status(), StatusCode::ACCEPTED);
    }

    /// A limiter that fails never lets the request through unlimited: the
    /// 500 of `unexpected`, reported, without reaching the use case.
    #[test]
    fn a_failing_rate_limiter_returns_500_and_reports_it() {
        let mut endpoint = endpoint(resent, d31());
        endpoint.state.rate_limiter = Arc::new(FakeRateLimiterAdapter::failing());

        let response = endpoint.post("ana@example.com");

        assert_unexpected_problem(response);
        assert_eq!(
            endpoint.faults.reported(),
            vec!["fake rate limiter outage".to_string()]
        );
        assert!(endpoint.use_case.emails().is_empty());
    }

    /// D31: at the cap of the in-memory limiter, a request with new keys gets
    /// the answer of a limiter that fails (above): the 500, reported,
    /// without reaching the use case. A resend uses three keys (IP, account
    /// per minute, account per hour), so a cap of 3 fits one request.
    #[test]
    fn at_the_cap_of_the_limiter_returns_the_answer_of_a_failing_limiter() {
        let mut endpoint = endpoint(resent, d31());
        endpoint.state.rate_limiter = Arc::new(InMemoryRateLimiterAdapter::new(
            Arc::new(FixedClockAdapter),
            NonZeroUsize::new(3).expect("invariante: 3 > 0"),
        ));
        let first = endpoint.post("a@example.com");

        let response = endpoint.post_from(peer(2), HeaderMap::new(), "b@example.com");

        assert_eq!(first.status(), StatusCode::ACCEPTED);
        assert_unexpected_problem(response);
        assert_eq!(endpoint.faults.reported().len(), 1);
        assert_eq!(endpoint.use_case.emails(), vec!["a@example.com"]);
    }

    /// Without the connection address the IP is unknown: a wiring error,
    /// answered through `unexpected`, never without a limit.
    #[test]
    fn without_a_connection_address_returns_500_and_reports_it() {
        let endpoint = endpoint(resent, d31());

        let response =
            endpoint.post_from(ConnectionAddress(None), HeaderMap::new(), "ana@example.com");

        assert_unexpected_problem(response);
        assert_eq!(endpoint.faults.reported().len(), 1);
        assert!(endpoint.use_case.emails().is_empty());
    }

    /// Behind a trusted proxy, the IP comes from `X-Forwarded-For`: two
    /// clients behind the same proxy have their own limit.
    #[test]
    fn behind_a_trusted_proxy_each_forwarded_client_has_its_own_limit() {
        let endpoint = endpoint_behind(
            resent,
            ResendVerificationCodeLimits {
                per_ip: RateLimit::per_hour(max(1)),
                ..generous()
            },
            ClientIpSource::forwarded_for(1),
        );
        let from = |client: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert("x-forwarded-for", HeaderValue::from_static(client));
            headers
        };
        endpoint.post_from(peer(1), from("203.0.113.7"), "a@example.com");

        let other_client = endpoint.post_from(peer(1), from("203.0.113.8"), "b@example.com");
        let same_client = endpoint.post_from(peer(1), from("203.0.113.7"), "c@example.com");

        assert_eq!(other_client.status(), StatusCode::ACCEPTED);
        assert_eq!(same_client.status(), StatusCode::TOO_MANY_REQUESTS);
    }

    /// Without a trusted proxy the header is the client's word: ignored.
    #[test]
    fn without_a_trusted_proxy_the_forwarded_header_is_ignored() {
        let endpoint = endpoint(
            resent,
            ResendVerificationCodeLimits {
                per_ip: RateLimit::per_hour(max(1)),
                ..generous()
            },
        );
        let mut spoofed = HeaderMap::new();
        spoofed.insert("x-forwarded-for", HeaderValue::from_static("203.0.113.8"));
        endpoint.post("a@example.com");

        let response = endpoint.post_from(peer(1), spoofed, "b@example.com");

        assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    }
}
