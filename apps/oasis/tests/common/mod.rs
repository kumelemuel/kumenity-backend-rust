//! Black-box helpers for HTTP characterization tests.
//!
//! The tests only depend on the HTTP contract (paths, JSON bodies, status
//! codes, error codes, JWT format), so they survive moving modules around.
//! The one exception is the construction of the app in `app()`: it uses
//! `oasis::build_app_with` with the production adapters, except for a fixed
//! verification code (`FixedVerificationCodeAdapter`), a spy instead of the
//! SMTP delivery (`SpyVerificationCodeDeliveryAdapter`), and accounts in
//! memory (`InMemoryAccountAdapter`, as with `IDENTITY_STORE=memory`).
//! `app_resending()` is the same app with a sequence of codes, so that a
//! resend draws a code other than the registration's, and with the spy of
//! the delivery in the test's hands. `app_at(clock)` is `app()` on a clock
//! the test moves (the expiry of the code, D24).
//!
//! Every app gets the client address of a connection from a `MockConnectInfo`
//! layer (`CLIENT`), as `oasis::serve` records it from the socket: the limits
//! by IP need it (D31). A request that carries its own `ConnectInfo`
//! (`post_json_from`) keeps it. The apps above limit identify, register,
//! authenticate and verify with high thresholds (`generous_limits`), so that
//! no test with many requests hits them; `app_with_d31_limits()` has the
//! values of D31, for the tests of the 429.
#![allow(dead_code)]

use axum::{
    Router,
    body::Body,
    extract::{ConnectInfo, connect_info::MockConnectInfo},
};
use bizmoune_application::testing::{
    FakeClockAdapter, FakeVerificationCodeAdapter, FixedVerificationCodeAdapter,
    SpyVerificationCodeDeliveryAdapter,
};
use bizmoune_infrastructure::persistence::in_memory::in_memory_account::InMemoryAccountAdapter;
use edge_http::RateLimit;
use http::{Request, StatusCode, header};
use http_body_util::BodyExt;
use oasis::{
    BizmouneAdapters, build_app_with,
    config::{jwt::JwtConfig, rate_limit::RateLimitConfig, verification_code::VerificationCodeKey},
};
use serde_json::{Value, json};
use std::{
    net::SocketAddr,
    num::NonZeroU32,
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};
use tower::ServiceExt;

pub const SECRET: &str = "characterization-secret";
/// The HMAC key of the verification codes (D24): its own, not `SECRET`.
pub const CODE_KEY: &str = "characterization-verification-code-key";
pub const ACCOUNT_ID: &str = "6f1c1a9e-3a3e-4d7b-9d0c-2f5b0f6a7c11";
pub const PASSWORD: &str = "s3cret-password";
/// The verification code every account of `app()` gets.
pub const VERIFICATION_CODE: u32 = 424_242;

pub struct TestResponse {
    pub status: StatusCode,
    pub content_type: Option<String>,
    /// `Retry-After`, only in a 429 (D31).
    pub retry_after: Option<String>,
    pub body: Value,
    pub raw_body: String,
}

/// The production adapters of `bizmoune`, with accounts in memory and `delivery`.
fn production(delivery: Arc<SpyVerificationCodeDeliveryAdapter>) -> BizmouneAdapters {
    BizmouneAdapters::production(
        &JwtConfig {
            secret: SECRET.to_string(),
            expiration_time: 3600,
        },
        &VerificationCodeKey::new(CODE_KEY.to_string()).expect("a key of 32 bytes or more"),
        Arc::new(InMemoryAccountAdapter::new()),
        delivery,
    )
}

/// The client of every request without its own `ConnectInfo`.
pub const CLIENT: &str = "192.0.2.1";

/// The rate limits of D31, except identify, register, authenticate and
/// verify, at 1000 per window: they do not cut the tests that make many
/// requests from `CLIENT`. Resend keeps the values of D31, which its tests
/// rely on.
pub fn generous_limits() -> RateLimitConfig {
    let high = NonZeroU32::new(1000).expect("1000 > 0");
    let mut limits = RateLimitConfig::default();
    limits.bizmoune.identify.per_ip = RateLimit::per_minute(high);
    limits.bizmoune.register.per_ip = RateLimit::per_hour(high);
    limits.bizmoune.authenticate.per_ip = RateLimit::per_minute(high);
    limits.bizmoune.authenticate.per_identifier = RateLimit::per_minute(high);
    limits.bizmoune.verify.per_ip = RateLimit::per_minute(high);
    limits
}

/// The app of `bizmoune` and `limits`, with the address of `CLIENT` on every
/// connection.
async fn served(bizmoune: BizmouneAdapters, limits: RateLimitConfig) -> Router {
    build_app_with(bizmoune, limits)
        .await
        .expect("app builds")
        .layer(MockConnectInfo(client(CLIENT)))
}

pub async fn app() -> Router {
    served(
        BizmouneAdapters {
            verification_codes: Arc::new(FixedVerificationCodeAdapter::new(VERIFICATION_CODE)),
            ..production(Arc::new(SpyVerificationCodeDeliveryAdapter::new()))
        },
        generous_limits(),
    )
    .await
}

/// `app()` with the rate limits of D31 (`RateLimitConfig::default()`), on a
/// clock that stands still: every request falls at the start of its window,
/// so `Retry-After` is the whole window, however long the test takes.
pub async fn app_with_d31_limits() -> Router {
    served(
        BizmouneAdapters {
            verification_codes: Arc::new(FixedVerificationCodeAdapter::new(VERIFICATION_CODE)),
            clock: Arc::new(FakeClockAdapter::at(SystemTime::now())),
            ..production(Arc::new(SpyVerificationCodeDeliveryAdapter::new()))
        },
        RateLimitConfig::default(),
    )
    .await
}

/// `app()` on `clock`, which the test moves: codes are issued and expire
/// by it (D24).
pub async fn app_at(clock: Arc<FakeClockAdapter>) -> Router {
    served(
        BizmouneAdapters {
            verification_codes: Arc::new(FixedVerificationCodeAdapter::new(VERIFICATION_CODE)),
            clock,
            ..production(Arc::new(SpyVerificationCodeDeliveryAdapter::new()))
        },
        generous_limits(),
    )
    .await
}

/// The codes of `app_resending()`, in order: the registration draws the
/// first one and the first resend the second one.
pub const RESENT_CODES: [u32; 2] = [424_242, 515_151];

/// `app()` with the codes of `RESENT_CODES` and the delivery `delivery`.
pub async fn app_resending(delivery: Arc<SpyVerificationCodeDeliveryAdapter>) -> Router {
    served(
        BizmouneAdapters {
            verification_codes: Arc::new(FakeVerificationCodeAdapter::sequence(RESENT_CODES)),
            ..production(delivery)
        },
        generous_limits(),
    )
    .await
}

/// A client address, as the server records it from the connection
/// (`into_make_service_with_connect_info`).
pub fn client(ip: &str) -> SocketAddr {
    SocketAddr::new(ip.parse().expect("valid test IP"), 40_000)
}

/// `post_json` from the connection of `from`.
pub fn post_json_from(path: &str, body: Value, from: SocketAddr) -> Request<Body> {
    let mut request = post_json(path, body);
    request.extensions_mut().insert(ConnectInfo(from));
    request
}

/// `POST /auth/verification-code/resend` for `email`, from `from`.
pub async fn resend_from(app: &Router, email: &str, from: SocketAddr) -> TestResponse {
    send(
        app,
        post_json_from(
            "/auth/verification-code/resend",
            json!({ "email": email }),
            from,
        ),
    )
    .await
}

/// `resend_from` a fixed client.
pub async fn resend(app: &Router, email: &str) -> TestResponse {
    resend_from(app, email, client(CLIENT)).await
}

pub async fn send(app: &Router, request: Request<Body>) -> TestResponse {
    let response = app.clone().oneshot(request).await.expect("request failed");
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .map(|value| value.to_str().expect("ASCII content-type").to_string());
    let retry_after = response
        .headers()
        .get(header::RETRY_AFTER)
        .map(|value| value.to_str().expect("ASCII retry-after").to_string());
    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("body read failed")
        .to_bytes();
    let raw_body = String::from_utf8_lossy(&bytes).to_string();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    TestResponse {
        status,
        content_type,
        retry_after,
        body,
        raw_body,
    }
}

pub fn post_json(path: &str, body: Value) -> Request<Body> {
    Request::post(path)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .expect("valid request")
}

pub fn post_json_with_auth(path: &str, authorization: &str, body: Value) -> Request<Body> {
    Request::post(path)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::AUTHORIZATION, authorization)
        .body(Body::from(body.to_string()))
        .expect("valid request")
}

pub async fn register(app: &Router, username: &str, email: &str, password: &str) -> TestResponse {
    send(
        app,
        post_json(
            "/auth/register",
            json!({ "username": username, "email": email, "password": password }),
        ),
    )
    .await
}

/// Problem Details (RFC 9457, D5): the generic `type` and `title` of the
/// status, today's message in `detail` and the stable `code` as an extension
/// member.
pub fn assert_error(response: &TestResponse, status: StatusCode, code: &str, message: &str) {
    let (kind, title) = problem_kind(status);
    assert_eq!(response.status, status, "body: {}", response.raw_body);
    assert_eq!(
        response.content_type.as_deref(),
        Some("application/problem+json")
    );
    assert_eq!(
        response.body,
        json!({
            "type": kind,
            "title": title,
            "status": status.as_u16(),
            "detail": message,
            "code": code,
        })
    );
}

/// The 401 of the bearer-token middleware (D22): a Problem without `detail`.
pub fn assert_unauthenticated(response: &TestResponse) {
    assert_eq!(response.status, StatusCode::UNAUTHORIZED);
    assert_eq!(
        response.content_type.as_deref(),
        Some("application/problem+json")
    );
    assert_eq!(
        response.body,
        json!({
            "type": "/problems/unauthorized",
            "title": "Unauthorized",
            "status": 401,
            "code": "IDENTITY_UNAUTHENTICATED",
        })
    );
}

fn problem_kind(status: StatusCode) -> (&'static str, &'static str) {
    match status {
        StatusCode::BAD_REQUEST => ("/problems/validation", "Invalid request"),
        StatusCode::UNAUTHORIZED => ("/problems/unauthorized", "Unauthorized"),
        StatusCode::NOT_FOUND => ("/problems/not-found", "Not found"),
        StatusCode::CONFLICT => ("/problems/conflict", "Conflict"),
        other => panic!("no characterization test expects a Problem {other}"),
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock after the Unix epoch")
        .as_secs()
}

/// Mints an HS256 JWT with `sub` and `exp`, the format the API accepts.
pub fn token_for(sub: &str, secret: &str, exp: u64) -> String {
    jsonwebtoken::encode(
        &jsonwebtoken::Header::default(),
        &json!({ "sub": sub, "exp": exp }),
        &jsonwebtoken::EncodingKey::from_secret(secret.as_bytes()),
    )
    .expect("token can be encoded")
}

pub fn valid_token_for(sub: &str) -> String {
    token_for(sub, SECRET, now() + 3600)
}

pub fn expired_token_for(sub: &str) -> String {
    token_for(sub, SECRET, now() - 3600)
}

/// `sub` of a token the API issued, checked against `SECRET` and `exp`.
pub fn subject_of(token: &str) -> Value {
    jsonwebtoken::decode::<Value>(
        token,
        &jsonwebtoken::DecodingKey::from_secret(SECRET.as_bytes()),
        &jsonwebtoken::Validation::default(),
    )
    .expect("a valid HS256 token")
    .claims["sub"]
        .clone()
}
