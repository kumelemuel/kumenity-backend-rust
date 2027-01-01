use super::{
    codes,
    rate_limits::{RateLimiting, fault},
    requests::identify::IdentifyAccountHttpRequest,
    responses::identified::IdentifyAccountHttpResponse,
};
use axum::{
    Json,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use bizmoune_application::{
    errors::not_found::NotFound,
    ports::inbound::identify_account_use_case::IdentifyAccountUseCase,
    queries::identify_account::{
        IdentifyAccountError, IdentifyAccountQuery, IdentifyAccountResource,
    },
};
use edge_http::{ConnectionAddress, Problem, RateLimit};
use kernel::{Failure, FaultReporter};
use std::sync::Arc;

/// The limit of identify (D31): by IP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IdentifyAccountLimits {
    pub per_ip: RateLimit,
}

/// What `identify` needs: its use case, the reporter of tree B and its limit.
#[derive(Clone)]
pub struct IdentifyAccountState {
    pub use_case: Arc<dyn IdentifyAccountUseCase>,
    pub faults: Arc<dyn FaultReporter>,
    pub rate_limiting: RateLimiting,
    pub limits: IdentifyAccountLimits,
}

/// `POST /auth/identify`. The limit by IP goes first (D27: it mitigates the
/// enumeration of accounts).
pub async fn identify(
    State(state): State<IdentifyAccountState>,
    connection: ConnectionAddress,
    headers: HeaderMap,
    Json(request): Json<IdentifyAccountHttpRequest>,
) -> Response {
    if let Some(refused) = state
        .rate_limiting
        .refuse(
            "identify",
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
        .execute(IdentifyAccountQuery::from(request))
        .await
    {
        Ok(found) => (
            StatusCode::OK,
            Json(IdentifyAccountHttpResponse::from(found)),
        )
            .into_response(),
        Err(Failure::Expected(error)) => match error {
            IdentifyAccountError::NotFound(leaf) => not_found(leaf),
        },
        Err(Failure::Unexpected(error)) => fault(&error, state.faults.as_ref()),
    }
}

/// One helper per leaf (ERR-4), naming every variant, with no wildcard.
fn not_found(leaf: NotFound<IdentifyAccountResource>) -> Response {
    match leaf.resource {
        IdentifyAccountResource::Account => {
            Problem::not_found(codes::IDENTITY_ACCOUNT_NOT_FOUND_MESSAGE)
                .with_code(codes::IDENTITY_ACCOUNT_NOT_FOUND)
                .into_response()
        }
    }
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
    use bizmoune_application::{
        queries::identify_account::IdentifyAccountResponse, testing::block_on,
    };
    use kernel::{BoxFuture, Fault};
    use std::{
        future::ready,
        sync::atomic::{AtomicUsize, Ordering},
    };

    type Outcome = Result<IdentifyAccountResponse, Failure<IdentifyAccountError>>;

    /// Answers the same outcome and counts its calls.
    struct SpyIdentifyAccountUseCase(fn() -> Outcome, AtomicUsize);

    impl IdentifyAccountUseCase for SpyIdentifyAccountUseCase {
        fn execute(&self, _query: IdentifyAccountQuery) -> BoxFuture<'_, Outcome> {
            self.1.fetch_add(1, Ordering::SeqCst);
            Box::pin(ready((self.0)()))
        }
    }

    struct Endpoint {
        state: IdentifyAccountState,
        use_case: Arc<SpyIdentifyAccountUseCase>,
        faults: Arc<SpyFaultReporterAdapter>,
    }

    /// Only the limit under test bites.
    fn generous() -> IdentifyAccountLimits {
        IdentifyAccountLimits {
            per_ip: RateLimit::per_minute(max(1000)),
        }
    }

    fn endpoint(outcome: fn() -> Outcome, limits: IdentifyAccountLimits) -> Endpoint {
        let use_case = Arc::new(SpyIdentifyAccountUseCase(outcome, AtomicUsize::new(0)));
        let faults = Arc::new(SpyFaultReporterAdapter::default());
        Endpoint {
            state: IdentifyAccountState {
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
            let request = IdentifyAccountHttpRequest {
                identify: "ana".to_string(),
            };
            block_on(identify(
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

    fn found() -> Outcome {
        Ok(IdentifyAccountResponse {
            username: "ana".to_string(),
            status: "active".to_string(),
        })
    }

    /// D31: 20 per minute per IP. Over it, 429 without reaching the use
    /// case; another IP has its own limit.
    #[test]
    fn identify_is_limited_per_ip() {
        let endpoint = endpoint(
            found,
            IdentifyAccountLimits {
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
        let mut endpoint = endpoint(found, generous());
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
        let endpoint = endpoint(found, generous());

        assert_unexpected_problem(endpoint.post_from(ConnectionAddress(None)));
        assert_eq!(endpoint.faults.reported().len(), 1);
        assert_eq!(endpoint.calls(), 0);
    }

    #[test]
    fn an_identified_account_returns_200_with_username_and_status() {
        let response = respond(found);

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_of(response), r#"{"username":"ana","status":"active"}"#);
    }

    #[test]
    fn an_account_not_found_returns_404_identity_account_not_found() {
        let response = respond(|| {
            Err(Failure::expected(NotFound {
                resource: IdentifyAccountResource::Account,
            }))
        });

        assert_problem(
            response,
            StatusCode::NOT_FOUND,
            "IDENTITY_ACCOUNT_NOT_FOUND",
            "No account was found with the provided information.",
        );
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
}
