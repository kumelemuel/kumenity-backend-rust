//! Test support for the HTTP adapter. The endpoints run with
//! `application::testing::block_on`: the doubles answer without real I/O.

use axum::{
    http::{StatusCode, header::CONTENT_TYPE},
    response::Response,
};
use communities_application::testing::block_on;
use kernel::{Fault, FaultReporter};
use std::sync::Mutex;

/// Body of D7, until `unexpected.rs` goes away with Problem Details (R30b).
pub const D7_BODY: &str = r#"{"code":"INTERNAL_ERROR","message":"We couldn't complete your request right now. Please try again."}"#;

/// Body of the 500 (D14): all the client sees of a `Fault`, without `detail`.
pub const UNEXPECTED_PROBLEM: &str = r#"{"type":"/problems/unexpected","title":"Unexpected error","status":500,"code":"INTERNAL_ERROR"}"#;

/// Asserts a Problem Details response (D5): `application/problem+json`, the
/// generic `type` and `title` of its status, today's message in `detail` and
/// the stable `code` as an extension member.
pub fn assert_problem(response: Response, status: StatusCode, code: &str, detail: &str) {
    let (kind, title) = match status {
        StatusCode::BAD_REQUEST => ("/problems/validation", "Invalid request"),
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
