pub mod config;
mod containers;
pub mod healthcheck;
mod server;

pub use crate::containers::bizmoune::{AccountStore, BizmouneAdapters};
use crate::{
    config::{app::AppConfig, rate_limit::RateLimitConfig},
    containers::app::AppContainer,
    server::Server,
};
use axum::Router;
use bizmoune_infrastructure::events::outbox_account_event_dispatcher::OutboxAccountEventDispatcher;
use kernel::Fault;
use std::{future::Future, net::SocketAddr, sync::Arc};
use tokio::{net::TcpListener, sync::watch};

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
    let container =
        AppContainer::build(bizmoune, village_entry_repository, config.rate_limits).await?;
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
    let container =
        AppContainer::build(bizmoune, containers::amenope::in_memory(), rate_limits).await?;
    Ok(Oasis::of(container))
}

/// Serves `oasis` on `listener`, with the dispatcher of the outbox running
/// next to it, until `shutdown` resolves: then it stops in order. The server
/// stops taking connections and ends the requests in course, and the
/// dispatcher ends the event in course; only then does `serve` return.
///
/// Each connection carries its peer address (`ConnectInfo`): the IP of the
/// rate limits (D31). Without it, every limited route answers 500.
pub async fn serve(
    listener: TcpListener,
    oasis: Oasis,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let (stop, stopped) = watch::channel(false);
    let events = tokio::spawn({
        let dispatcher = oasis.events.clone();
        async move { dispatcher.run(stopped).await }
    });
    let served = axum::serve(
        listener,
        oasis
            .router
            .into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown)
    .await;
    // The server is done (or failed): the dispatcher stops after it. A
    // closed channel also stops it.
    let _ = stop.send(true);
    let _ = events.await;
    served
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
