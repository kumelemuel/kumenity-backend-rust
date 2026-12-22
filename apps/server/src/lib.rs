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
///
/// Also fails if a store does not connect or migrate (`IAM_STORE`,
/// `COMMUNITIES_STORE`), or if the SMTP sender is not an address
/// (`SMTP_FROM`).
pub async fn build_app(config: &AppConfig) -> Result<Router, Fault> {
    let accounts = containers::iam::accounts(&config.iam_store).await?;
    let code_delivery = containers::iam::code_delivery(&config.smtp)?;
    let mut iam = IamAdapters::production(&config.jwt, accounts, code_delivery);
    if config.log_verification_codes {
        eprintln!(
            "LOG_VERIFICATION_CODES=true: verification codes go to stderr (development only)"
        );
        iam = iam.logging_verification_codes();
    }
    let communities = containers::communities::repository(&config.communities_store).await?;
    let container = AppContainer::build(iam, communities).await?;
    Ok(Server::build(container))
}

/// The path of `build_app` with the outbound adapters of `iam` given: the
/// HTTP tests hand in a fixed verification code and a spy of the delivery
/// here.
///
/// Fails like `build_app`.
pub async fn build_app_with(iam: IamAdapters) -> Result<Router, Fault> {
    let container = AppContainer::build(iam, containers::communities::in_memory()).await?;
    Ok(Server::build(container))
}
