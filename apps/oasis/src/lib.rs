pub mod config;
mod containers;
pub mod healthcheck;
mod server;

pub use crate::containers::bizmoune::{AccountStore, BizmouneAdapters};
use crate::{
    config::{app::AppConfig, outbox_retention::OutboxRetention, rate_limit::RateLimitConfig},
    containers::app::AppContainer,
    server::Server,
};
use axum::Router;
use bizmoune_infrastructure::events::outbox_account_event_dispatcher::OutboxAccountEventDispatcher;
use kernel::Fault;
use std::{
    future::Future,
    net::SocketAddr,
    pin::Pin,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{
    net::TcpListener,
    sync::{oneshot, watch},
    task::JoinHandle,
};

/// The port the server listens on, and the one `oasis healthcheck` asks.
pub const PORT: u16 = 3000;

/// What the `oasis` runs: the HTTP application and, next to it, the
/// dispatcher of the outbox of `bizmoune` (D48). `serve` runs both and stops
/// both.
pub struct Oasis {
    pub router: Router,
    pub events: Arc<OutboxAccountEventDispatcher>,
}

impl Oasis {
    fn of(container: AppContainer) -> Self {
        let events = container.bizmoune_events.clone();
        Self {
            router: Server::build(container),
            events,
        }
    }
}

/// Builds the `oasis` with its full composition root and the production
/// adapters.
///
/// Fails with the `Fault` of any adapter the composition root has to call
/// before serving (the decoy hash of D6).
///
/// Also fails if a store does not connect or migrate (`IDENTITY_STORE`,
/// `DIRECTORY_STORE`), or if the SMTP sender is not an address
/// (`SMTP_FROM`).
pub async fn build_app(config: &AppConfig) -> Result<Oasis, Fault> {
    let store = containers::bizmoune::accounts(&config.identity_store).await?;
    let code_delivery = containers::bizmoune::code_delivery(&config.smtp)?;
    let bizmoune = BizmouneAdapters::production(
        &config.access_tokens,
        &config.verification_code_key,
        &config.outbox_key,
        store,
        code_delivery,
    );
    let village_entry_repository = containers::amenope::repository(&config.directory_store).await?;
    let container = AppContainer::build(
        bizmoune,
        village_entry_repository,
        config.rate_limits,
        config.outbox_retention,
    )
    .await?;
    Ok(Oasis::of(container))
}

/// The path of `build_app` with the outbound adapters of `bizmoune` and the rate
/// limits given: the HTTP tests hand in a fixed verification code, a spy of
/// the delivery and a clock they move here, and thresholds that do not cut
/// their requests (D31).
///
/// Fails like `build_app`.
pub async fn build_app_with(
    bizmoune: BizmouneAdapters,
    rate_limits: RateLimitConfig,
) -> Result<Oasis, Fault> {
    let container = AppContainer::build(
        bizmoune,
        containers::amenope::in_memory(),
        rate_limits,
        OutboxRetention::default(),
    )
    .await?;
    Ok(Oasis::of(container))
}

/// Serves `oasis` on `listener`, with the dispatcher of the outbox running
/// next to it, until `shutdown` resolves: then it stops in order. The server
/// stops taking connections and ends the requests in course, and the
/// dispatcher ends the event in course; only then does `serve` return.
///
/// If the dispatcher ends on its own while serving (a panic in a subscriber
/// or in the outbox), the server stops in the same order and `serve` fails:
/// without it, registrations and resends would answer with no code ever
/// going out. A panic of the dispatcher while stopping also fails `serve`.
///
/// Each connection carries its peer address (`ConnectInfo`): the IP of the
/// rate limits (D31). Without it, every limited route answers 500.
pub async fn serve(
    listener: TcpListener,
    oasis: Oasis,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let (stop, stopped) = watch::channel(false);
    let dispatcher = oasis.events.clone();
    let events = tokio::spawn(async move { dispatcher.run(stopped).await });
    let router = oasis.router;
    serve_beside(events, stop, shutdown, move |until| async move {
        axum::serve(
            listener,
            router.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .with_graceful_shutdown(until)
        .await
    })
    .await
}

/// What the server waits for to stop gracefully.
type Until = Pin<Box<dyn Future<Output = ()> + Send>>;

/// Runs `server` until `shutdown` resolves or `events` ends on its own,
/// whichever comes first (`server` gets that as its graceful shutdown).
/// Then it tells `events` to stop (`stop`) and waits for it.
async fn serve_beside<S, F>(
    events: JoinHandle<()>,
    stop: watch::Sender<bool>,
    shutdown: impl Future<Output = ()> + Send + 'static,
    server: S,
) -> std::io::Result<()>
where
    S: FnOnce(Until) -> F,
    F: Future<Output = std::io::Result<()>>,
{
    let (ended, ended_early) = oneshot::channel::<()>();
    let events = tokio::spawn(async move {
        let joined = events.await;
        let _ = ended.send(());
        joined
    });
    let died = Arc::new(AtomicBool::new(false));
    let until = {
        let died = died.clone();
        Box::pin(async move {
            tokio::select! {
                () = shutdown => {}
                _ = ended_early => died.store(true, Ordering::SeqCst),
            }
        })
    };
    let served = server(until).await;
    // The server is done (or failed): the dispatcher stops after it. A
    // closed channel also stops it.
    let _ = stop.send(true);
    let joined = events.await.map_err(std::io::Error::other)?;
    if died.load(Ordering::SeqCst) {
        let cause = joined.err().map(|e| format!(": {e}")).unwrap_or_default();
        return Err(std::io::Error::other(format!(
            "the dispatcher of the outbox stopped while serving{cause}"
        )));
    }
    served?;
    joined.map_err(std::io::Error::other)
}

/// Resolves on SIGTERM (what `docker stop` sends to PID 1) or SIGINT (Ctrl-C).
/// If a handler cannot be installed, that signal never resolves: the other
/// one still stops the server.
pub async fn shutdown_signal() {
    let interrupt = async {
        if tokio::signal::ctrl_c().await.is_err() {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = interrupt => {}
        () = terminate => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// A server that answers once its graceful shutdown resolves, and tells
    /// the test it was asked to stop.
    type Served = Pin<Box<dyn Future<Output = std::io::Result<()>> + Send>>;

    fn server_until_shutdown(asked: oneshot::Sender<()>) -> impl FnOnce(Until) -> Served {
        move |until| {
            Box::pin(async move {
                until.await;
                let _ = asked.send(());
                Ok(())
            })
        }
    }

    /// A dispatcher that runs until told to stop.
    fn dispatcher_until_stopped(mut stopped: watch::Receiver<bool>) -> JoinHandle<()> {
        tokio::spawn(async move {
            while !*stopped.borrow() {
                if stopped.changed().await.is_err() {
                    return;
                }
            }
        })
    }

    #[tokio::test]
    async fn a_shutdown_stops_the_server_and_then_the_dispatcher() {
        let (stop, stopped) = watch::channel(false);
        let (asked, was_asked) = oneshot::channel();

        let served = tokio::time::timeout(
            Duration::from_secs(5),
            serve_beside(
                dispatcher_until_stopped(stopped),
                stop,
                async {},
                server_until_shutdown(asked),
            ),
        )
        .await
        .expect("stops in time");

        assert!(served.is_ok(), "{served:?}");
        assert!(was_asked.await.is_ok());
    }

    /// ERR-1: a dispatcher that dies while serving stops the server, and
    /// `serve` fails instead of answering with no code going out.
    #[tokio::test]
    async fn a_dispatcher_that_panics_stops_the_server_and_fails() {
        let (stop, _stopped) = watch::channel(false);
        let (asked, was_asked) = oneshot::channel();
        let dying = tokio::spawn(async { panic!("a subscriber panicked") });

        let served = tokio::time::timeout(
            Duration::from_secs(5),
            serve_beside(
                dying,
                stop,
                std::future::pending(),
                server_until_shutdown(asked),
            ),
        )
        .await
        .expect("stops in time");

        let error = served.expect_err("fails");
        assert!(
            error
                .to_string()
                .starts_with("the dispatcher of the outbox stopped while serving"),
            "{error}"
        );
        assert!(was_asked.await.is_ok(), "the server was asked to stop");
    }

    #[tokio::test]
    async fn a_dispatcher_that_returns_while_serving_also_fails() {
        let (stop, _stopped) = watch::channel(false);
        let (asked, _was_asked) = oneshot::channel();

        let served = serve_beside(
            tokio::spawn(async {}),
            stop,
            std::future::pending(),
            server_until_shutdown(asked),
        )
        .await;

        assert!(served.is_err(), "{served:?}");
    }

    /// A panic of the dispatcher while stopping is not dropped.
    #[tokio::test]
    async fn a_dispatcher_that_panics_while_stopping_fails() {
        let (stop, mut stopped) = watch::channel(false);
        let (asked, _was_asked) = oneshot::channel();
        let panics_on_stop = tokio::spawn(async move {
            let _ = stopped.changed().await;
            panic!("panicked while stopping");
        });

        let served =
            serve_beside(panics_on_stop, stop, async {}, server_until_shutdown(asked)).await;

        assert!(served.is_err(), "{served:?}");
    }
}
