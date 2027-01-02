use infrastructure_stderr::StderrFaultReporterAdapter;
use kernel::FaultReporter;
use oasis::{PORT, build_app, config::app::AppConfig, healthcheck, serve, shutdown_signal};
use std::{
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};

/// How long `oasis healthcheck` waits for `GET /health`.
const HEALTHCHECK_TIMEOUT: Duration = Duration::from_secs(2);

#[tokio::main]
async fn main() {
    // `oasis healthcheck`: the image's `HEALTHCHECK`. It needs no configuration.
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, PORT));
        let healthy = healthcheck::probe(address, HEALTHCHECK_TIMEOUT).await;
        std::process::exit(if healthy { 0 } else { 1 });
    }

    let config = AppConfig::load().unwrap_or_else(|e| {
        eprintln!("Configuration error: {}", e);
        std::process::exit(1);
    });

    let app = build_app(&config).await.unwrap_or_else(|fault| {
        // `Display` of a `Fault` is opaque on purpose (ERR-4): the reporter
        // is what shows the cause to the operator (ERR-4.12).
        StderrFaultReporterAdapter.report(&fault);
        std::process::exit(1);
    });

    let address = SocketAddr::from((Ipv4Addr::UNSPECIFIED, PORT));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .unwrap_or_else(|e| {
            eprintln!("Cannot bind {address}: {e}");
            std::process::exit(1);
        });

    // SIGTERM or SIGINT: the server and the dispatcher of the outbox stop
    // in order, and the process exits with 0.
    if let Err(e) = serve(listener, app, shutdown_signal()).await {
        eprintln!("Server error: {e}");
        std::process::exit(1);
    }
}
