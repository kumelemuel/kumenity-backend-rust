pub mod config;
mod containers;
pub mod healthcheck;
mod server;

pub use crate::containers::bizmoune::BizmouneAdapters;
use crate::{
    config::{app::AppConfig, rate_limit::RateLimitConfig},
    containers::app::AppContainer,
    server::Server,
};
use axum::Router;
use kernel::Fault;
use std::net::SocketAddr;
use tokio::net::TcpListener;

/// The port the server listens on, and the one `oasis healthcheck` asks.
pub const PORT: u16 = 3000;

/// Builds the HTTP application with its full composition root and the
/// production adapters.
///
/// Fails with the `Fault` of any adapter the composition root has to call
/// before serving (the decoy hash of D6).
///
/// Also fails if a store does not connect or migrate (`IDENTITY_STORE`,
/// `COMMUNITIES_STORE`), or if the SMTP sender is not an address
/// (`SMTP_FROM`).
pub async fn build_app(config: &AppConfig) -> Result<Router, Fault> {
    let accounts = containers::bizmoune::accounts(&config.identity_store).await?;
    let code_delivery = containers::bizmoune::code_delivery(&config.smtp)?;
    let bizmoune = BizmouneAdapters::production(
        &config.jwt,
        &config.verification_code_key,
        accounts,
        code_delivery,
    );
    let village_entry_repository =
        containers::amenope::repository(&config.communities_store).await?;
    let container =
        AppContainer::build(bizmoune, village_entry_repository, config.rate_limits).await?;
    Ok(Server::build(container))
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
) -> Result<Router, Fault> {
    let container =
        AppContainer::build(bizmoune, containers::amenope::in_memory(), rate_limits).await?;
    Ok(Server::build(container))
}

/// Serves `app` on `listener` until it fails. Each connection carries its
/// peer address (`ConnectInfo`): the IP of the rate limits (D31). Without
/// it, every limited route answers 500.
pub async fn serve(listener: TcpListener, app: Router) -> std::io::Result<()> {
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}
