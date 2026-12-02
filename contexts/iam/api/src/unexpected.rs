use super::{
    api_error_http_response::ApiErrorHttpResponse,
    codes::{INTERNAL_ERROR, INTERNAL_ERROR_MESSAGE},
};
use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use kernel::{Fault, FaultReporter};

/// Tree B (ERR-1): generic 500 (D7), without exposing the `Fault` detail to
/// the client. Used by every `fold` and by the middleware of `IamApi::protect`.
pub fn unexpected(fault: &Fault, reporter: &dyn FaultReporter) -> Response {
    // The `Fault` goes to the `FaultReporter`, never to the client (ERR-4).
    // R30 replaces the body with Problem Details (`edge_http::unexpected`).
    reporter.report(fault);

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

    #[test]
    fn unexpected_fault_is_reported() {
        let reporter = SpyFaultReporterAdapter::default();
        let fault = Fault::new("connection refused: db.internal:5432");

        let _ = unexpected(&fault, &reporter);

        assert_eq!(
            reporter.reported(),
            vec!["connection refused: db.internal:5432".to_string()]
        );
    }
}
