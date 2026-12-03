pub mod config;
mod containers;
pub mod healthcheck;
mod server;

pub use crate::containers::iam::IamAdapters;
use crate::{config::app::AppConfig, containers::app::AppContainer, server::Server};
use axum::Router;
use kernel::Fault;

/// The port the server listens on, and the one `app healthcheck` asks.
pub const PORT: u16 = 3000;

/// Builds the HTTP application with its full composition root and the
/// production adapters.
///
/// Fails with the `Fault` of any adapter the composition root has to call
/// before serving (the decoy hash of D6).
pub async fn build_app(config: &AppConfig) -> Result<Router, Fault> {
    build_app_with(IamAdapters::production(&config.jwt)).await
}

/// The path of `build_app` with the outbound adapters of `iam` given: the
/// HTTP tests hand in a fixed verification code here.
///
/// Fails like `build_app`.
pub async fn build_app_with(iam: IamAdapters) -> Result<Router, Fault> {
    let container = AppContainer::build(iam).await?;
    Ok(Server::build(container))
}
