//! El diálogo con el servidor, contra un servidor SMTP falso en
//! `127.0.0.1` (sin Mailpit, siempre corre): qué manda el cliente en cada
//! modo de TLS, y qué clase de `Fault` deja cada respuesta del servidor.
//!
//! El servidor falso registra todo lo que recibe y contesta según un guion:
//! un saludo y una respuesta por comando. Cuando el guion no tiene respuesta
//! para un comando, cierra la conexión.
//!
//! Tres clases de `smtp_fault` no se provocan aquí, por su motivo:
//! - `sin respuesta a tiempo`: el adaptador espera 10 s (`TIMEOUT`) y no lo
//!   expone; provocarla alarga cada corrida en eso.
//! - `error del cliente`: lettre la usa para errores internos suyos (por
//!   ejemplo, un `STARTTLS` exigido que el servidor no ofrece), y su
//!   clasificación cambia entre versiones; no hay un escenario estable.
//! - `error de TLS`: lettre la usa al armar el conector TLS (certificados,
//!   parámetros). Un handshake que falla contra el servidor lo clasifica
//!   como error de conexión: lo fija `tls_starts_with_a_tls_handshake`.

use bizmoune_application::ports::outbound::verification_code_delivery_gateway::VerificationCodeDeliveryGateway;
use bizmoune_domain::model::account::{code_validation::CodeValidation, email::Email};
use bizmoune_infrastructure_smtp::{SmtpSettings, SmtpTls, SmtpVerificationCodeDeliveryAdapter};
use std::sync::{Arc, Mutex};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};

/// Respuestas del servidor falso.
struct Script {
    greeting: &'static str,
    /// `(prefijo del comando, respuesta)`.
    replies: &'static [(&'static str, &'static str)],
}

/// Un servidor como el de cualquier proveedor: ofrece `STARTTLS`.
const OFFERS_STARTTLS: &[(&str, &str)] = &[
    ("EHLO", "250-fake.test\r\n250 STARTTLS\r\n"),
    ("STARTTLS", "454 4.7.0 TLS not available now\r\n"),
    ("MAIL FROM", "421 4.3.2 service shutting down\r\n"),
];

/// Levanta el servidor falso para una conexión y devuelve su puerto y lo que
/// el cliente mandó (se completa cuando la conexión termina).
async fn fake_server(script: Script) -> (u16, Arc<Mutex<Vec<u8>>>) {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .expect("invariante: hay un puerto libre en 127.0.0.1");
    let port = listener
        .local_addr()
        .expect("invariante: el listener tiene dirección")
        .port();
    let received = Arc::new(Mutex::new(Vec::new()));
    let log = received.clone();
    tokio::spawn(async move {
        let Ok((mut socket, _)) = listener.accept().await else {
            return;
        };
        if socket.write_all(script.greeting.as_bytes()).await.is_err() {
            return;
        }
        let mut buffer = [0u8; 4096];
        loop {
            let read = match socket.read(&mut buffer).await {
                Ok(0) | Err(_) => return,
                Ok(read) => read,
            };
            let chunk = &buffer[..read];
            log.lock()
                .expect("invariante: mutex sin envenenar")
                .extend_from_slice(chunk);
            let line = String::from_utf8_lossy(chunk).to_uppercase();
            let Some((_, reply)) = script
                .replies
                .iter()
                .find(|(command, _)| line.starts_with(command))
            else {
                return;
            };
            if socket.write_all(reply.as_bytes()).await.is_err() {
                return;
            }
        }
    });
    (port, received)
}

fn settings(port: u16, tls: SmtpTls) -> SmtpSettings {
    SmtpSettings {
        host: "localhost".into(),
        port,
        from: "no-reply@example.com".into(),
        credentials: None,
        tls,
    }
}

/// Intenta una entrega y devuelve el detalle del `Fault` y lo que recibió el
/// servidor.
async fn attempt(script: Script, tls: SmtpTls) -> (String, Vec<u8>) {
    let (port, received) = fake_server(script).await;
    let adapter = SmtpVerificationCodeDeliveryAdapter::new(&settings(port, tls))
        .expect("invariante: los settings de prueba son válidos");
    let fault = adapter
        .deliver(
            &Email::new("ana@example.com".into()).expect("invariante: email válido"),
            &CodeValidation::new(123_456).expect("invariante: código válido"),
        )
        .await
        .expect_err("el servidor falso no deja entregar");
    let received = received
        .lock()
        .expect("invariante: mutex sin envenenar")
        .clone();
    (fault.detail().to_string(), received)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_uppercase()
}

/// `none` (Mailpit): nunca pide `STARTTLS`, aunque el servidor lo ofrezca.
#[tokio::test]
async fn without_tls_the_client_never_asks_for_starttls() {
    let (fault, received) = attempt(
        Script {
            greeting: "220 fake.test ESMTP\r\n",
            replies: OFFERS_STARTTLS,
        },
        SmtpTls::None,
    )
    .await;

    let received = text(&received);
    assert!(received.contains("MAIL FROM"), "{received}");
    assert!(!received.contains("STARTTLS"), "{received}");
    assert_eq!(fault, "smtp: rechazo transitorio del servidor (421)");
}

/// `starttls` (587): saluda en claro y pide `STARTTLS` antes de mandar nada
/// del mensaje.
#[tokio::test]
async fn starttls_asks_for_tls_before_the_message() {
    let (fault, received) = attempt(
        Script {
            greeting: "220 fake.test ESMTP\r\n",
            replies: OFFERS_STARTTLS,
        },
        SmtpTls::StartTls,
    )
    .await;

    let received = text(&received);
    assert!(received.starts_with("EHLO"), "{received}");
    assert!(received.contains("STARTTLS"), "{received}");
    assert!(!received.contains("MAIL FROM"), "{received}");
    assert_eq!(fault, "smtp: rechazo transitorio del servidor (454)");
}

/// `tls` (465): el primer byte ya es un registro de handshake de TLS
/// (`0x16`), no un comando en claro. El saludo en claro del servidor falso
/// rompe el handshake, y lettre lo clasifica como error de conexión.
#[tokio::test]
async fn tls_starts_with_a_tls_handshake() {
    let (fault, received) = attempt(
        Script {
            greeting: "220 fake.test ESMTP\r\n",
            replies: &[],
        },
        SmtpTls::Tls,
    )
    .await;

    assert_eq!(received.first(), Some(&0x16), "{:?}", text(&received));
    assert!(!text(&received).contains("EHLO"));
    assert_eq!(fault, "smtp: error de conexión");
}

/// Un saludo que no es una respuesta SMTP.
#[tokio::test]
async fn a_greeting_that_is_not_smtp_is_an_invalid_response() {
    let (fault, _) = attempt(
        Script {
            greeting: "hola, no soy un servidor SMTP\r\n",
            replies: &[],
        },
        SmtpTls::None,
    )
    .await;

    assert_eq!(fault, "smtp: respuesta inválida del servidor");
}
