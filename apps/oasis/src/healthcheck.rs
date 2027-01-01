//! `oasis healthcheck`: the probe of the image's `HEALTHCHECK`. The final image
//! carries only the binary (no shell, no curl), so the binary itself asks
//! `GET /health` of the server running next to it.

use std::{io, net::SocketAddr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

const REQUEST: &[u8] = b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";

/// `true` if `GET /health` at `address` answers 200 within `timeout`.
pub async fn probe(address: SocketAddr, timeout: Duration) -> bool {
    match tokio::time::timeout(timeout, status_line(address)).await {
        Ok(Ok(line)) => line.starts_with(b"HTTP/1.1 200 "),
        Ok(Err(_)) | Err(_) => false,
    }
}

/// The start of the response, enough to hold its status line.
async fn status_line(address: SocketAddr) -> io::Result<Vec<u8>> {
    let mut stream = TcpStream::connect(address).await?;
    stream.write_all(REQUEST).await?;
    let mut line = Vec::with_capacity(16);
    (&mut stream).take(16).read_to_end(&mut line).await?;
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        containers::{app::AppContainer, bizmoune::BizmouneAdapters},
        server::Server,
    };
    use axum::{Router, http::StatusCode, routing::get};
    use kernel::{Fault, FaultReporter};
    use std::sync::Arc;
    use tokio::net::TcpListener;

    const TIMEOUT: Duration = Duration::from_millis(500);

    /// Never called: no route of these tests fails.
    struct StubFaultReporterAdapter;

    impl FaultReporter for StubFaultReporterAdapter {
        fn report(&self, _fault: &Fault) {}
    }

    async fn serve(router: Router) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("local address");
        tokio::spawn(async move { axum::serve(listener, router).await });
        address
    }

    #[tokio::test]
    async fn a_running_server_is_healthy() {
        let container = AppContainer::assemble(
            BizmouneAdapters::doubles(),
            Arc::new(StubFaultReporterAdapter),
        )
        .await
        .expect("invariante: los dobles sanos arrancan");
        let address = serve(Server::build(container)).await;

        assert!(probe(address, TIMEOUT).await);
    }

    #[tokio::test]
    async fn a_health_other_than_200_is_unhealthy() {
        let router =
            Router::new().route("/health", get(|| async { StatusCode::SERVICE_UNAVAILABLE }));
        let address = serve(router).await;

        assert!(!probe(address, TIMEOUT).await);
    }

    #[tokio::test]
    async fn nothing_listening_is_unhealthy() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("local address");
        drop(listener);

        assert!(!probe(address, TIMEOUT).await);
    }

    #[tokio::test]
    async fn a_server_that_never_answers_is_unhealthy() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("local address");
        // Accepts and holds the connection without ever answering.
        tokio::spawn(async move {
            let (_stream, _) = listener.accept().await.expect("accept");
            std::future::pending::<()>().await;
        });

        assert!(!probe(address, TIMEOUT).await);
    }
}
