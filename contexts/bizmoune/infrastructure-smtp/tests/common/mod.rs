//! Mailpit de prueba para los tests de este crate (van con `#[ignore]`).
//!
//! Mailpit lo levanta quien corre los tests. Su SMTP llega en `TEST_SMTP_URL`
//! (`smtp://host:puerto`) y su API, en `TEST_MAILPIT_API_URL`
//! (`http://host:puerto`): en el CI, el servicio `mailpit` del job
//! `rust-containers`; en local, por ejemplo,
//!
//! ```sh
//! docker run --rm -d --name bizmoune-test-mailpit -p 1025:1025 -p 8025:8025 \
//!   -e MP_SMTP_AUTH_ACCEPT_ANY=true -e MP_SMTP_AUTH_ALLOW_INSECURE=true \
//!   -e 'MP_SMTP_ALLOWED_RECIPIENTS=@example\.com$' axllent/mailpit:v1.35.1
//! TEST_SMTP_URL=smtp://127.0.0.1:1025 TEST_MAILPIT_API_URL=http://127.0.0.1:8025 \
//!   cargo test -p bizmoune-infrastructure-smtp -- --ignored
//! docker stop bizmoune-test-mailpit
//! ```
//!
//! Las tres variables `MP_*` importan: aceptar cualquier credencial sin TLS
//! deja probar la autenticación, y la lista de destinatarios permitidos deja
//! provocar un rechazo del servidor (`@rejected.test` no pasa).
//!
//! Sin las variables, cada test falla con este mismo mensaje: nunca se salta
//! en silencio. Cada test usa destinatarios propios, así que corren en
//! paralelo sin pisarse.
#![allow(dead_code)]

use bizmoune_infrastructure_smtp::{SmtpCredentials, SmtpSettings, SmtpTls};
use serde_json::Value;
use std::{
    future::Future,
    sync::{
        OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const SMTP_VARIABLE: &str = "TEST_SMTP_URL";
const API_VARIABLE: &str = "TEST_MAILPIT_API_URL";

/// Runtime compartido de varios hilos.
pub fn on_runtime<F: Future>(future: F) -> F::Output {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME
        .get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("invariante: el runtime de los tests arranca")
        })
        .block_on(future)
}

fn variable(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| {
        panic!(
            "invariante: falta {name}. Levanta Mailpit y exporta {SMTP_VARIABLE} y \
             {API_VARIABLE} (tests/common/mod.rs)"
        )
    })
}

/// Host y puerto del SMTP de `TEST_SMTP_URL`.
fn smtp_address() -> (String, u16) {
    let url = variable(SMTP_VARIABLE);
    let address = url
        .strip_prefix("smtp://")
        .unwrap_or_else(|| panic!("invariante: {SMTP_VARIABLE} tiene la forma smtp://host:puerto"));
    let (host, port) = address
        .trim_end_matches('/')
        .rsplit_once(':')
        .unwrap_or_else(|| panic!("invariante: {SMTP_VARIABLE} lleva el puerto"));
    let port = port
        .parse()
        .unwrap_or_else(|_| panic!("invariante: el puerto de {SMTP_VARIABLE} es un número"));
    (host.to_string(), port)
}

/// Los settings del Mailpit de prueba: sin TLS y sin credenciales.
pub fn mailpit() -> SmtpSettings {
    let (host, port) = smtp_address();
    SmtpSettings {
        host,
        port,
        from: "Kumenity <no-reply@example.com>".into(),
        credentials: None,
        tls: SmtpTls::None,
    }
}

/// Los de `mailpit()`, con credenciales (Mailpit acepta cualquiera).
pub fn mailpit_with_credentials(password: &str) -> SmtpSettings {
    SmtpSettings {
        credentials: Some(SmtpCredentials {
            username: "mailer".into(),
            password: password.into(),
        }),
        ..mailpit()
    }
}

/// Un destinatario que ningún otro test usa, en `domain`.
pub fn unique_recipient(domain: &str) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("invariante: el reloj está después de 1970")
        .as_nanos();
    format!(
        "to-{nanos}-{}-{}@{domain}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    )
}

async fn get(path: &str) -> Value {
    let url = format!("{}{path}", variable(API_VARIABLE).trim_end_matches('/'));
    reqwest::get(&url)
        .await
        .unwrap_or_else(|error| panic!("invariante: la API de Mailpit responde ({error})"))
        .json()
        .await
        .expect("invariante: la API de Mailpit responde JSON")
}

/// Los mensajes que recibió `recipient`, como los devuelve la API de Mailpit
/// (`/api/v1/message/{id}`). Espera hasta 5 segundos a que llegue al menos
/// `expected`.
pub async fn messages_to(recipient: &str, expected: usize) -> Vec<Value> {
    for _ in 0..50 {
        let found = get(&format!("/api/v1/search?query=to:%22{recipient}%22")).await;
        let ids: Vec<String> = found["messages"]
            .as_array()
            .map(|messages| {
                messages
                    .iter()
                    .filter_map(|m| m["ID"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if ids.len() >= expected {
            let mut messages = Vec::new();
            for id in ids {
                messages.push(get(&format!("/api/v1/message/{id}")).await);
            }
            return messages;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Vec::new()
}
