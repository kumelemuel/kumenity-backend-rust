//! `oasis::serve` over a real socket: the path of `main`. The other HTTP tests
//! go through `oneshot` and insert the connection address by hand, so only
//! this one sees whether the server records it.

mod common;

use bizmoune_application::testing::SpyVerificationCodeDeliveryAdapter;
use common::*;
use std::{sync::Arc, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::oneshot,
    time::{sleep, timeout},
};

/// The status line of a raw HTTP/1.1 `POST` to `path` with `body`.
async fn post_over_tcp(address: std::net::SocketAddr, path: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(address).await.expect("connects");
    let request = format!(
        "POST {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(request.as_bytes()).await.expect("writes");
    let mut response = String::new();
    timeout(Duration::from_secs(5), stream.read_to_string(&mut response))
        .await
        .expect("answers in time")
        .expect("reads");
    response.lines().next().unwrap_or_default().to_string()
}

/// D31: the limits by IP need the connection address. With it, an unknown
/// account answers its 404; without it, the route would answer 500.
#[tokio::test]
async fn serve_records_the_connection_address_for_the_rate_limits() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("binds");
    let address = listener.local_addr().expect("has an address");
    tokio::spawn(oasis::serve(
        listener,
        oasis().await,
        std::future::pending(),
    ));

    let status = post_over_tcp(
        address,
        "/auth/verification-code/resend",
        r#"{"email":"nobody@example.com"}"#,
    )
    .await;

    assert_eq!(status, "HTTP/1.1 404 Not Found");
}

/// D48: `serve` runs the dispatcher of the outbox next to the server, so a
/// registration's code arrives without anyone calling it. Once `shutdown`
/// resolves, the server and the dispatcher stop, and `serve` returns.
#[tokio::test]
async fn serve_delivers_the_outbox_and_stops_in_order_on_shutdown() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("binds");
    let address = listener.local_addr().expect("has an address");
    let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());
    let (shut_down, shutdown) = oneshot::channel::<()>();
    let served = tokio::spawn(oasis::serve(
        listener,
        oasis_delivering_to(delivery.clone()).await,
        async move {
            let _ = shutdown.await;
        },
    ));

    let status = post_over_tcp(
        address,
        "/auth/register",
        r#"{"username":"ana","email":"ana@example.com","password":"s3cret-password"}"#,
    )
    .await;
    timeout(Duration::from_secs(5), async {
        while delivery.deliveries().is_empty() {
            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .expect("the dispatcher delivers the code");
    shut_down.send(()).expect("serve is waiting");
    let stopped = timeout(Duration::from_secs(5), served)
        .await
        .expect("serve stops in time")
        .expect("serve does not panic");

    assert_eq!(status, "HTTP/1.1 201 Created");
    assert_eq!(
        delivery.deliveries(),
        vec![("ana@example.com".to_string(), VERIFICATION_CODE)]
    );
    assert!(stopped.is_ok(), "{stopped:?}");
}
