use app::{build_app, config::app::AppConfig};
use infrastructure_stderr::StderrFaultReporterAdapter;
use shared::FaultReporter;

#[tokio::main]
async fn main() {
    let config = AppConfig::load().unwrap_or_else(|e| {
        eprintln!("Configuration error: {}", e);
        std::process::exit(1);
    });

    let app = build_app(&config).await.unwrap_or_else(|fault| {
        // `Display` of a `Fault` is opaque on purpose (ERR-4): the reporter
        // is what shows the cause to the operator (ERR-4.12).
        StderrFaultReporterAdapter.report(&fault);
        eprintln!("Startup error: {fault}");
        std::process::exit(1);
    });

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000")
        .await
        .unwrap_or_else(|e| {
            eprintln!("Cannot bind 0.0.0.0:3000: {e}");
            std::process::exit(1);
        });

    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("Server error: {e}");
        std::process::exit(1);
    }
}
