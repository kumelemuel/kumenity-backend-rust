use super::{rate_limits::fault, responses::verification_keys::JwkSetHttpResponse};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use bizmoune_application::{
    ports::inbound::list_verification_keys_use_case::ListVerificationKeysUseCase,
    queries::list_verification_keys::ListVerificationKeysQuery,
};
use kernel::{Failure, FaultReporter};
use std::sync::Arc;

/// What `jwks` needs: its use case and the reporter of tree B.
#[derive(Clone)]
pub struct ListVerificationKeysState {
    pub use_case: Arc<dyn ListVerificationKeysUseCase>,
    pub faults: Arc<dyn FaultReporter>,
}

/// `GET /.well-known/jwks.json`: the JWK Set with the public keys that
/// verify the access tokens, without authentication. Anyone can verify a
/// token with it; nobody can issue one.
pub async fn jwks(State(state): State<ListVerificationKeysState>) -> Response {
    // Exhaustive `fold` of the contract into the transport (ERR-4.5): the
    // contract has no expected error.
    match state.use_case.execute(ListVerificationKeysQuery).await {
        Ok(keys) => (StatusCode::OK, Json(JwkSetHttpResponse::from(keys))).into_response(),
        Err(Failure::Expected(error)) => match error {},
        Err(Failure::Unexpected(error)) => fault(&error, state.faults.as_ref()),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{SpyFaultReporterAdapter, assert_unexpected_problem, body_of},
        *,
    };
    use bizmoune_application::{
        queries::list_verification_keys::{
            ListVerificationKeysError, ListVerificationKeysResponse, PublishedVerificationKey,
        },
        testing::block_on,
    };
    use kernel::{BoxFuture, Fault};
    use std::future::ready;

    type Outcome = Result<ListVerificationKeysResponse, Failure<ListVerificationKeysError>>;

    struct StubListVerificationKeysUseCase(fn() -> Outcome);

    impl ListVerificationKeysUseCase for StubListVerificationKeysUseCase {
        fn execute(&self, _query: ListVerificationKeysQuery) -> BoxFuture<'_, Outcome> {
            Box::pin(ready((self.0)()))
        }
    }

    fn respond(outcome: fn() -> Outcome, faults: Arc<SpyFaultReporterAdapter>) -> Response {
        block_on(jwks(State(ListVerificationKeysState {
            use_case: Arc::new(StubListVerificationKeysUseCase(outcome)),
            faults,
        })))
    }

    fn key(kid: &str) -> PublishedVerificationKey {
        PublishedVerificationKey {
            kid: kid.to_string(),
            alg: "RS256".to_string(),
            modulus: format!("modulus-of-{kid}"),
            exponent: "AQAB".to_string(),
        }
    }

    #[test]
    fn the_keys_are_a_jwk_set_of_rsa_signing_keys() {
        let response = respond(
            || {
                Ok(ListVerificationKeysResponse {
                    keys: vec![key("first"), key("second")],
                })
            },
            Arc::new(SpyFaultReporterAdapter::default()),
        );

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()["content-type"],
            "application/json",
            "RFC 7517 JWK Set as JSON"
        );
        assert_eq!(
            body_of(response),
            concat!(
                r#"{"keys":["#,
                r#"{"kty":"RSA","use":"sig","alg":"RS256","kid":"first","n":"modulus-of-first","e":"AQAB"},"#,
                r#"{"kty":"RSA","use":"sig","alg":"RS256","kid":"second","n":"modulus-of-second","e":"AQAB"}"#,
                r#"]}"#
            )
        );
    }

    #[test]
    fn a_fault_returns_500_with_the_unexpected_problem_and_reports_it() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = respond(
            || Err(Failure::Unexpected(Fault::new("key store unreachable"))),
            faults.clone(),
        );

        assert_unexpected_problem(response);
        assert_eq!(faults.reported(), vec!["key store unreachable".to_string()]);
    }
}
