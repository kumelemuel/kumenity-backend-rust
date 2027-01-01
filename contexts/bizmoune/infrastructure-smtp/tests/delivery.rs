//! Lo que el puerto no puede afirmar: que el mensaje llega al destinatario y
//! lleva el código. Contra Mailpit real (`common`), ignorado como la batería.

mod common;

use bizmoune_application::ports::outbound::verification_code_delivery_gateway::VerificationCodeDeliveryGateway;
use bizmoune_domain::model::account::{code_validation::CodeValidation, email::Email};
use bizmoune_infrastructure_smtp::{SmtpSettings, SmtpVerificationCodeDeliveryAdapter};
use common::{mailpit, mailpit_with_credentials, messages_to, on_runtime, unique_recipient};

async fn deliver(settings: &SmtpSettings, to: &str, code: u32) {
    let adapter = SmtpVerificationCodeDeliveryAdapter::new(settings)
        .expect("invariante: los settings de Mailpit son válidos");
    adapter
        .deliver(
            &Email::new(to.into()).expect("invariante: email de prueba válido"),
            &CodeValidation::new(code).expect("invariante: código de prueba válido"),
        )
        .await
        .expect("Mailpit acepta el mensaje");
}

/// D23: el mensaje llega al destinatario, una vez, y lleva el código.
#[test]
#[ignore = "necesita Mailpit: TEST_SMTP_URL (tests/common/mod.rs)"]
fn the_message_reaches_the_recipient_with_the_code() {
    on_runtime(async {
        let to = unique_recipient("example.com");

        deliver(&mailpit(), &to, 482_913).await;

        let messages = messages_to(&to, 1).await;
        assert_eq!(messages.len(), 1, "{messages:?}");
        let message = &messages[0];
        assert_eq!(message["To"][0]["Address"], to.as_str(), "{message}");
        assert_eq!(
            message["From"]["Address"], "no-reply@example.com",
            "{message}"
        );
        let text = message["Text"].as_str().unwrap_or_default();
        assert!(text.contains("482913"), "{text}");
    });
}

/// Un código con ceros a la izquierda no existe (seis dígitos, desde
/// 100000), pero el mensaje lleva exactamente el número: ni con separadores
/// ni con otro formato.
#[test]
#[ignore = "necesita Mailpit: TEST_SMTP_URL (tests/common/mod.rs)"]
fn the_code_goes_as_six_plain_digits() {
    on_runtime(async {
        let to = unique_recipient("example.com");

        deliver(&mailpit(), &to, 100_000).await;

        let messages = messages_to(&to, 1).await;
        let text = messages
            .first()
            .and_then(|m| m["Text"].as_str())
            .unwrap_or_default()
            .to_string();
        assert!(text.contains("100000"), "{text}");
    });
}

/// Con credenciales, el adaptador se autentica y entrega (Mailpit acepta
/// cualquiera sin TLS: `MP_SMTP_AUTH_*`, en `common`).
#[test]
#[ignore = "necesita Mailpit: TEST_SMTP_URL (tests/common/mod.rs)"]
fn delivers_with_credentials() {
    on_runtime(async {
        let to = unique_recipient("example.com");

        deliver(&mailpit_with_credentials("any-password"), &to, 654_321).await;

        assert_eq!(messages_to(&to, 1).await.len(), 1);
    });
}
