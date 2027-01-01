//! Test support for the HTTP adapter. The endpoints run with
//! `application::testing::block_on`: the doubles answer without real I/O.

use super::rate_limits::RateLimiting;
use axum::{
    http::{
        StatusCode,
        header::{CONTENT_TYPE, RETRY_AFTER},
    },
    response::Response,
};
use bizmoune_application::testing::block_on;
use edge_http::{
    ClientIpSource, ConnectionAddress, RateDecision, RateLimit, RateLimiter,
    testing::FakeRateLimiterAdapter,
};
use kernel::{BoxFuture, Fault, FaultReporter};
use std::{
    future::ready,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    num::NonZeroU32,
    sync::{Arc, Mutex},
};

/// Body of the 500 (D14): all the client sees of a `Fault`, without `detail`.
pub const UNEXPECTED_PROBLEM: &str = r#"{"type":"/problems/unexpected","title":"Unexpected error","status":500,"code":"INTERNAL_ERROR"}"#;

/// Asserts a Problem Details response (D5): `application/problem+json`, the
/// generic `type` and `title` of its status, today's message in `detail` and
/// the stable `code` as an extension member.
pub fn assert_problem(response: Response, status: StatusCode, code: &str, detail: &str) {
    let (kind, title) = match status {
        StatusCode::BAD_REQUEST => ("/problems/validation", "Invalid request"),
        StatusCode::UNAUTHORIZED => ("/problems/unauthorized", "Unauthorized"),
        StatusCode::NOT_FOUND => ("/problems/not-found", "Not found"),
        StatusCode::CONFLICT => ("/problems/conflict", "Conflict"),
        other => panic!("invariante: ningún test espera un Problem {other}"),
    };
    assert_eq!(response.status(), status);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/problem+json");
    assert_eq!(
        body_of(response),
        format!(
            r#"{{"type":"{kind}","title":"{title}","status":{},"detail":"{detail}","code":"{code}"}}"#,
            status.as_u16()
        )
    );
}

/// Asserts the 500 of a `Fault` (D14).
pub fn assert_unexpected_problem(response: Response) {
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/problem+json");
    assert_eq!(body_of(response), UNEXPECTED_PROBLEM);
}

pub fn body_of(response: Response) -> String {
    let bytes = block_on(axum::body::to_bytes(response.into_body(), usize::MAX))
        .expect("invariante: el cuerpo de un Json se lee entero");
    String::from_utf8(bytes.to_vec()).expect("invariante: un Json es UTF-8")
}

/// Records the detail of every `Fault` it receives.
#[derive(Default)]
pub struct SpyFaultReporterAdapter(Mutex<Vec<String>>);

impl SpyFaultReporterAdapter {
    pub fn reported(&self) -> Vec<String> {
        self.0
            .lock()
            .expect("invariante: ningún test entra en pánico con el lock")
            .clone()
    }
}

impl FaultReporter for SpyFaultReporterAdapter {
    fn report(&self, fault: &Fault) {
        self.0
            .lock()
            .expect("invariante: ningún test entra en pánico con el lock")
            .push(fault.detail().to_string());
    }
}

/// Double of `RateLimiter` (TDD-2: `Spy`): lets every attempt through and
/// records its key, in order.
#[derive(Default)]
pub struct SpyRateLimiterAdapter(Mutex<Vec<String>>);

impl SpyRateLimiterAdapter {
    pub fn keys(&self) -> Vec<String> {
        self.0
            .lock()
            .expect("invariante: ningún test entra en pánico con el lock")
            .clone()
    }
}

impl RateLimiter for SpyRateLimiterAdapter {
    fn attempt<'a>(
        &'a self,
        key: &'a str,
        _limit: RateLimit,
    ) -> BoxFuture<'a, Result<RateDecision, Fault>> {
        self.0
            .lock()
            .expect("invariante: ningún test entra en pánico con el lock")
            .push(key.to_owned());
        Box::pin(ready(Ok(RateDecision::Allowed)))
    }
}

/// Counters that let everything through and record their keys, with the IP
/// of the connection.
pub fn recording_limiting() -> (RateLimiting, Arc<SpyRateLimiterAdapter>) {
    let spy = Arc::new(SpyRateLimiterAdapter::default());
    let limiting = RateLimiting {
        rate_limiter: spy.clone(),
        client_ip: ClientIpSource::connection(),
    };
    (limiting, spy)
}

/// Counters that start empty, with the IP of the connection.
pub fn limiting() -> RateLimiting {
    RateLimiting {
        rate_limiter: Arc::new(FakeRateLimiterAdapter::new()),
        client_ip: ClientIpSource::connection(),
    }
}

/// A limiter that cannot answer (tree B).
pub fn failing_limiting() -> RateLimiting {
    RateLimiting {
        rate_limiter: Arc::new(FakeRateLimiterAdapter::failing()),
        client_ip: ClientIpSource::connection(),
    }
}

pub fn max(n: u32) -> NonZeroU32 {
    NonZeroU32::new(n).expect("invariante: límite de prueba > 0")
}

/// A client connected from `192.0.2.{last}`.
pub fn peer(last: u8) -> ConnectionAddress {
    ConnectionAddress(Some(SocketAddr::new(
        IpAddr::V4(Ipv4Addr::new(192, 0, 2, last)),
        40_000,
    )))
}

/// The 429 of a rate limit (D31), with its `Retry-After` in seconds.
pub fn assert_rate_limited(response: Response, retry_after: &str) {
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()[CONTENT_TYPE], "application/problem+json");
    assert_eq!(response.headers()[RETRY_AFTER], retry_after);
    assert_eq!(
        body_of(response),
        r#"{"type":"/problems/too-many-requests","title":"Too many requests","status":429,"detail":"Too many requests. Please try again later.","code":"IDENTITY_RATE_LIMITED"}"#
    );
}
