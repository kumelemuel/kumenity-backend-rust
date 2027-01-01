//! ERR-4: ningún `Fault` de SMTP lleva el código ni la contraseña SMTP, ni en
//! el `Display` ni en el `Debug` del detalle (lo que muestra el reporter).
//!
//! Dos fallas: el servidor no responde (sin Mailpit, siempre corre) y el
//! servidor rechaza el destinatario después de autenticarse (contra Mailpit,
//! ignorado como la batería: `common`).

mod common;

use bizmoune_application::ports::outbound::verification_code_delivery_gateway::VerificationCodeDeliveryGateway;
use bizmoune_domain::model::account::{code_validation::CodeValidation, email::Email};
use bizmoune_infrastructure_smtp::{
    SmtpCredentials, SmtpSettings, SmtpTls, SmtpVerificationCodeDeliveryAdapter,
};
use common::{mailpit_with_credentials, on_runtime, unique_recipient};
use kernel::Fault;

const PASSWORD: &str = "s3cret-smtp-password";
const CODE: u32 = 739_201;

async fn fault_of(settings: &SmtpSettings, to: &str) -> Fault {
    let adapter = SmtpVerificationCodeDeliveryAdapter::new(settings)
        .expect("invariante: los settings de prueba son válidos");
    adapter
        .deliver(
            &Email::new(to.into()).expect("invariante: email de prueba válido"),
            &CodeValidation::new(CODE).expect("invariante: código de prueba válido"),
        )
        .await
        .expect_err("la entrega falla")
}

/// Sin la contraseña ni el código, y exactamente `expected`: la clase del
/// error y su código SMTP, sin el texto del servidor ni del cliente, que
/// podría repetir lo que se le mandó.
fn assert_hides_secrets(fault: &Fault, expected: &str) {
    let shown = format!("{} | {:?}", fault.detail(), fault.detail());
    assert!(!shown.contains(PASSWORD), "{shown}");
    assert!(!shown.contains(&CODE.to_string()), "{shown}");
    assert_eq!(fault.detail().to_string(), expected);
}

/// Un puerto en el que nadie escucha: el `bind` de un puerto libre que se
/// suelta en seguida.
fn closed_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .and_then(|listener| listener.local_addr())
        .map(|address| address.port())
        .expect("invariante: hay un puerto libre en 127.0.0.1")
}

#[test]
fn a_server_that_does_not_answer_is_a_fault_without_secrets() {
    on_runtime(async {
        let settings = SmtpSettings {
            host: "127.0.0.1".into(),
            port: closed_port(),
            from: "no-reply@example.com".into(),
            credentials: Some(SmtpCredentials {
                username: "mailer".into(),
                password: PASSWORD.into(),
            }),
            tls: SmtpTls::None,
        };

        let fault = fault_of(&settings, "ana@example.com").await;

        assert_hides_secrets(&fault, "smtp: error de conexión");
    });
}

/// Mailpit solo acepta destinatarios `@example.com`: el rechazo llega
/// después de autenticarse, con el mensaje del servidor.
#[test]
#[ignore = "necesita Mailpit: TEST_SMTP_URL (tests/common/mod.rs)"]
fn a_rejected_recipient_is_a_fault_without_secrets() {
    on_runtime(async {
        let to = unique_recipient("rejected.test");

        let fault = fault_of(&mailpit_with_credentials(PASSWORD), &to).await;

        assert_hides_secrets(&fault, "smtp: rechazo permanente del servidor (550)");
    });
}

/// Un `SMTP_FROM` que no es una dirección detiene el arranque, y el `Fault`
/// no repite el valor recibido.
#[test]
fn a_sender_that_is_not_an_address_is_a_startup_fault_without_the_value() {
    let settings = SmtpSettings {
        host: "127.0.0.1".into(),
        port: closed_port(),
        from: "remitente-secreto sin arroba".into(),
        credentials: None,
        tls: SmtpTls::None,
    };

    let fault = SmtpVerificationCodeDeliveryAdapter::new(&settings)
        .err()
        .expect("el arranque falla");

    let shown = format!("{} | {:?}", fault.detail(), fault.detail());
    assert!(!shown.contains("remitente-secreto"), "{shown}");
    assert_eq!(
        fault.detail().to_string(),
        "smtp: remitente inválido (SMTP_FROM)"
    );
}

/// `Email` acepta un local con espacios y `Mailbox` no: la entrega falla
/// antes de conectar, y el `Fault` (que va al `FaultReporter`, D32) no lleva
/// la dirección ni el código.
#[test]
fn a_recipient_the_mailer_refuses_is_a_fault_without_the_address() {
    on_runtime(async {
        let settings = SmtpSettings {
            host: "127.0.0.1".into(),
            port: closed_port(),
            from: "no-reply@example.com".into(),
            credentials: None,
            tls: SmtpTls::None,
        };

        let fault = fault_of(&settings, "dos palabras@example.com").await;

        assert!(!fault.detail().to_string().contains("palabras"));
        assert_hides_secrets(&fault, "smtp: destinatario inválido");
    });
}
