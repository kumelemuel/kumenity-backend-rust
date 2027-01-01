use crate::containers::app::AppContainer;
use axum::{Router, http::StatusCode, response::IntoResponse, routing::get};
use edge_http::unexpected;
use kernel::{Fault, FaultReporter};
use std::{any::Any, sync::Arc};
use tower_http::{catch_panic::CatchPanicLayer, trace::TraceLayer};

/// `code` of the 500 of a panic (D14), the same as the contexts' own.
const INTERNAL_ERROR: &str = "INTERNAL_ERROR";

pub struct Server {}

impl Server {
    pub fn build(container: AppContainer) -> Router {
        let AppContainer {
            bizmoune,
            amenope,
            faults,
            ..
        } = container;

        let public = bizmoune.public();

        // `bizmoune` protects the routes of the other contexts without them
        // depending on it (HEX-1).
        let protected = bizmoune.protect(amenope.protected());

        let app = Router::new()
            .route("/health", get(health))
            .merge(public)
            .merge(protected);

        // `CatchPanicLayer` goes inside `TraceLayer`, so the trace records
        // the 500 of a panic.
        catch_panics(app, faults).layer(TraceLayer::new_for_http())
    }
}

/// Liveness probe of the container's healthcheck: 200 without a body and
/// without authentication. It belongs to no context, so it lives here.
async fn health() -> StatusCode {
    StatusCode::OK
}

/// Global handler of tree B for panics (ERR-4.7): a panic answers the 500
/// of D14 instead of dropping the connection, and its payload goes to the
/// `FaultReporter`, never to the client (ERR-4).
fn catch_panics(router: Router, reporter: Arc<dyn FaultReporter>) -> Router {
    router.layer(CatchPanicLayer::custom(
        move |payload: Box<dyn Any + Send + 'static>| {
            let fault = Fault::new(format!(
                "panic while handling a request: {}",
                panic_message(payload.as_ref())
            ));
            unexpected(&fault, reporter.as_ref())
                .with_code(INTERNAL_ERROR)
                .into_response()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::containers::bizmoune::BizmouneAdapters;
    use axum::{
        body::Body,
        http::{StatusCode, header::CONTENT_TYPE},
        routing::get,
    };
    use bizmoune_application::{
        commands::register_account::{
            RegisterAccountCommand, RegisterAccountError, RegisterAccountResponse,
        },
        ports::inbound::register_account_use_case::RegisterAccountUseCase,
    };
    use http::Request;
    use http_body_util::BodyExt;
    use kernel::{BoxFuture, Failure};
    use std::sync::Mutex;
    use tower::ServiceExt;

    /// Body of the 500 (D14): all the client sees of a panic, without
    /// `detail`.
    const UNEXPECTED_PROBLEM: &str = r#"{"type":"/problems/unexpected","title":"Unexpected error","status":500,"code":"INTERNAL_ERROR"}"#;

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
        let content_type = response.headers()[CONTENT_TYPE].clone();
        let body = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(content_type, "application/problem+json");
        assert_eq!(String::from_utf8_lossy(&body), UNEXPECTED_PROBLEM);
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

    /// Answers a panic: an invariant broken inside a use case.
    struct StubRegisterAccountUseCase;

    impl RegisterAccountUseCase for StubRegisterAccountUseCase {
        fn execute(
            &self,
            _command: RegisterAccountCommand,
        ) -> BoxFuture<'_, Result<RegisterAccountResponse, Failure<RegisterAccountError>>> {
            panic!("boom: invariant broken in a use case")
        }
    }

    /// TDD-1.9: `Server::build` itself applies `catch_panics`, by the same
    /// path as `build_app`: a panic answers the 500 of D14 and goes to the
    /// `FaultReporter` of the composition root.
    #[tokio::test]
    async fn a_panic_through_server_build_returns_500_and_is_reported() {
        let reporter = Arc::new(SpyFaultReporterAdapter::default());
        let mut container = AppContainer::assemble(BizmouneAdapters::doubles(), reporter.clone())
            .await
            .expect("invariante: los dobles sanos arrancan");
        container.bizmoune.register_account = Arc::new(StubRegisterAccountUseCase);
        let app = Server::build(container);
        let mut request = Request::post("/auth/register")
            .header(CONTENT_TYPE, "application/json")
            .body(Body::from(
                r#"{"username":"ana","email":"ana@example.com","password":"s3cret-password"}"#,
            ))
            .expect("request");
        // The limit by IP of register needs the connection address (D31).
        request
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
                [192, 0, 2, 1],
                40_000,
            ))));

        let response = app.oneshot(request).await.expect("response");

        let status = response.status();
        let content_type = response.headers()[CONTENT_TYPE].clone();
        let body = response
            .into_body()
            .collect()
            .await
            .expect("body")
            .to_bytes();
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(content_type, "application/problem+json");
        assert_eq!(String::from_utf8_lossy(&body), UNEXPECTED_PROBLEM);
        let reported = reporter.0.lock().expect("lock").clone();
        assert_eq!(reported.len(), 1, "{reported:?}");
        assert!(
            reported[0].contains("boom: invariant broken in a use case"),
            "{reported:?}"
        );
    }
}
