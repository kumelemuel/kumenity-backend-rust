use crate::{containers::app::AppContainer, middleware::auth::auth_middleware};
use axum::{
    Router,
    http::{StatusCode, header::CONTENT_TYPE},
    middleware,
    response::{IntoResponse, Response},
};
use shared::{Fault, FaultReporter};
use std::{any::Any, sync::Arc};
use tower_http::{catch_panic::CatchPanicLayer, trace::TraceLayer};

/// Interim body of every 500 (D7) until R30 moves the errors to Problem
/// Details. Hand-written so that `app` does not need `serde`.
const INTERNAL_ERROR_BODY: &str = r#"{"code":"INTERNAL_ERROR","message":"We couldn't complete your request right now. Please try again."}"#;

pub struct Server {}

impl Server {
    pub fn build(container: &AppContainer) -> Router {
        let iam_routes = container.iam.routes();
        let communities_routes = container.communities.routes();

        let public = Router::new()
            .merge(iam_routes.public())
            .merge(communities_routes.public());

        let protected = Router::new()
            .merge(iam_routes.protected())
            .merge(communities_routes.protected())
            .layer(middleware::from_fn_with_state(
                container.iam.verify_access_token.clone(),
                auth_middleware,
            ));

        let app = Router::new().merge(public).merge(protected);

        // `CatchPanicLayer` goes inside `TraceLayer`, so the trace records
        // the 500 of a panic.
        catch_panics(app, container.fault_reporter.clone()).layer(TraceLayer::new_for_http())
    }
}

/// Global handler of tree B for panics (ERR-4.7): a panic answers the 500
/// of D7 instead of dropping the connection, and its payload goes to the
/// `FaultReporter`, never to the client (ERR-4).
fn catch_panics(router: Router, reporter: Arc<dyn FaultReporter>) -> Router {
    router.layer(CatchPanicLayer::custom(
        move |payload: Box<dyn Any + Send + 'static>| {
            reporter.report(&Fault::new(format!(
                "panic while handling a request: {}",
                panic_message(payload.as_ref())
            )));
            internal_error()
        },
    ))
}

fn panic_message(payload: &(dyn Any + Send)) -> &str {
    if let Some(message) = payload.downcast_ref::<&'static str>() {
        message
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message
    } else {
        "non-string panic payload"
    }
}

fn internal_error() -> Response {
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        [(CONTENT_TYPE, "application/json")],
        INTERNAL_ERROR_BODY,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::{body::Body, routing::get};
    use http::Request;
    use http_body_util::BodyExt;
    use std::sync::Mutex;
    use tower::ServiceExt;

    /// Body of D7: all the client sees of a `Fault`.
    const D7_BODY: &str = r#"{"code":"INTERNAL_ERROR","message":"We couldn't complete your request right now. Please try again."}"#;

    #[derive(Default)]
    struct SpyFaultReporterAdapter(Mutex<Vec<String>>);

    impl FaultReporter for SpyFaultReporterAdapter {
        fn report(&self, fault: &Fault) {
            self.0
                .lock()
                .expect("invariante: ningún test entra en pánico con el lock")
                .push(fault.detail().to_string());
        }
    }

    fn panicking_app(reporter: Arc<SpyFaultReporterAdapter>) -> Router {
        let router = Router::new().route(
            "/panic",
            get(|| async {
                panic!("boom: invariant broken");
                #[allow(unreachable_code)]
                ""
            }),
        );
        catch_panics(router, reporter)
    }

    fn get_panic() -> Request<Body> {
        Request::builder()
            .uri("/panic")
            .body(Body::empty())
            .expect("request")
    }

    #[tokio::test]
    async fn a_panicking_route_returns_500() {
        let app = panicking_app(Arc::new(SpyFaultReporterAdapter::default()));

        let response = app.oneshot(get_panic()).await.expect("response");

        let status = response.status();
        let body = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(String::from_utf8_lossy(&body), D7_BODY);
    }

    #[tokio::test]
    async fn a_panic_is_reported_with_its_payload() {
        let reporter = Arc::new(SpyFaultReporterAdapter::default());
        let app = panicking_app(reporter.clone());

        app.oneshot(get_panic()).await.expect("response");

        let reported = reporter.0.lock().expect("lock").clone();
        assert_eq!(reported.len(), 1, "{reported:?}");
        assert!(
            reported[0].contains("boom: invariant broken"),
            "{reported:?}"
        );
    }
}
