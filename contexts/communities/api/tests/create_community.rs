//! `POST /communities/create` through `CommunitiesApi::protected()`, with a
//! stub use case (TDD-2): the api is tested without domain or infrastructure.

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header::CONTENT_TYPE},
};
use communities_api::CommunitiesApi;
use communities_application::{
    commands::create_community::{
        CreateCommunityCommand, CreateCommunityError, CreateCommunityResponse,
    },
    ports::inbound::create_community_use_case::CreateCommunityUseCase,
};
use shared::{BoxFuture, Failure, Fault, FaultReporter};
use std::sync::Arc;
use tower::ServiceExt;

/// Without an identity the use case is never reached: if it were, the test
/// would see a 500.
struct StubCreateCommunityUseCase;

impl CreateCommunityUseCase for StubCreateCommunityUseCase {
    fn execute(
        &self,
        _command: CreateCommunityCommand,
    ) -> BoxFuture<'_, Result<CreateCommunityResponse, Failure<CreateCommunityError>>> {
        Box::pin(async { Err(Failure::Unexpected(Fault::new("not reached"))) })
    }
}

/// Never called here: no test reaches a `Fault`.
struct StubFaultReporterAdapter;

impl FaultReporter for StubFaultReporterAdapter {
    fn report(&self, _fault: &Fault) {}
}

/// ERR-4.8: a route left without the auth middleware answers 401, not 500.
#[tokio::test]
async fn responds_401_without_authenticated_account() {
    let app = CommunitiesApi {
        create_community: Arc::new(StubCreateCommunityUseCase),
        faults: Arc::new(StubFaultReporterAdapter),
    }
    .protected();
    let request = Request::post("/communities/create")
        .header(CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"slug":"rust-chile","name":"Rust Chile","is_public":true}"#,
        ))
        .expect("invariante: petición de prueba válida");

    let response = app.oneshot(request).await.expect("response");

    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        response.headers()[CONTENT_TYPE],
        "application/problem+json",
        "the 401 is already Problem Details (R30 counts on it)"
    );
    let body = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let body = String::from_utf8_lossy(&body);
    assert!(
        body.contains(r#""type":"/problems/unauthorized""#),
        "{body}"
    );
}
