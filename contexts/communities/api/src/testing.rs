//! Test support for the HTTP adapter. The endpoints run with
//! `application::testing::block_on`: the doubles answer without real I/O.

use axum::response::Response;
use communities_application::testing::block_on;

/// Body of D7: all the client sees of a `Fault`.
pub const D7_BODY: &str = r#"{"code":"INTERNAL_ERROR","message":"We couldn't complete your request right now. Please try again."}"#;

pub fn body_of(response: Response) -> String {
    let bytes = block_on(axum::body::to_bytes(response.into_body(), usize::MAX))
        .expect("invariante: el cuerpo de un Json se lee entero");
    String::from_utf8(bytes.to_vec()).expect("invariante: un Json es UTF-8")
}
