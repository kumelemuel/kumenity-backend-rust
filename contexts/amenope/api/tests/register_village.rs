//! `POST /communities/create` through `AmenopeApi::protected()`, with a
//! stub use case (TDD-2): the api is tested without domain or infrastructure.

use amenope_api::AmenopeApi;
use amenope_application::{
    commands::register_village::{
        RegisterVillageCommand, RegisterVillageError, RegisterVillageResponse,
    },
    ports::inbound::register_village_use_case::RegisterVillageUseCase,
};
use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header::CONTENT_TYPE},
};
use kernel::{BoxFuture, Failure, Fault, FaultReporter};
use std::sync::Arc;
use tower::ServiceExt;

/// Without an identity the use case is never reached: if it were, the test
/// would see a 500.
struct StubRegisterVillageUseCase;

impl RegisterVillageUseCase for StubRegisterVillageUseCase {
    fn execute(
        &self,
        _command: RegisterVillageCommand,
    ) -> BoxFuture<'_, Result<RegisterVillageResponse, Failure<RegisterVillageError>>> {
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
    let app = AmenopeApi {
        register_village: Arc::new(StubRegisterVillageUseCase),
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
