use super::{
    api_error_http_response::ApiErrorHttpResponse,
    codes::{INTERNAL_ERROR, INTERNAL_ERROR_MESSAGE},
};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use shared::{Fault, FaultReporter};

/// Tree B (ERR-1): generic 500 (D7), without exposing the `Fault` detail to
/// the client. Used by every `fold` and by the middleware of `IamApi::protect`.
pub fn unexpected(fault: &Fault, _reporter: &dyn FaultReporter) -> Response {
    // INTERIM until R30 (ERR-4.7): the contexts do not receive the
    // `FaultReporter` yet (since R26 it is wired only in `app`). So that the
    // 500 is not silent (ERR-1.4), the detail goes to stderr. R30 replaces it
    // with `edge_http::unexpected(fault, reporter)`.
    eprintln!("iam: unexpected fault: {}", fault.detail());

    let body = ApiErrorHttpResponse {
        code: INTERNAL_ERROR.to_string(),
        message: INTERNAL_ERROR_MESSAGE.to_string(),
    };

    (StatusCode::INTERNAL_SERVER_ERROR, Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{D7_BODY, SpyFaultReporterAdapter, body_of},
        *,
    };

    #[test]
    fn unexpected_fault_maps_to_internal_server_error() {
        let fault = Fault::new("connection refused: db.internal:5432");

        let response = unexpected(&fault, &SpyFaultReporterAdapter::default());

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_of(response), D7_BODY);
    }
}
