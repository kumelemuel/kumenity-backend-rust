//! `GET /health`: the liveness probe of the container's healthcheck.

mod common;

use common::*;
use http::{Request, StatusCode};

fn get_health() -> Request<axum::body::Body> {
    Request::get("/health")
        .body(axum::body::Body::empty())
        .expect("valid request")
}

#[tokio::test]
async fn health_returns_200_with_an_empty_body_without_authentication() {
    let app = app().await;

    let response = send(&app, get_health()).await;

    assert_eq!(response.status, StatusCode::OK, "{}", response.raw_body);
    assert_eq!(response.raw_body, "");
    assert_eq!(response.content_type, None);
}
