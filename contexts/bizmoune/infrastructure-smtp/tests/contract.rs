//! Batería de contrato de `VerificationCodeDeliveryGateway` contra Mailpit
//! real. Necesita `TEST_SMTP_URL` y `TEST_MAILPIT_API_URL`, así que va
//! ignorada: el CI la corre con
//! `cargo test -p iam-infrastructure-smtp -- --ignored`. Mailpit: `common`.

mod common;

use common::{mailpit, on_runtime};
use iam_infrastructure_smtp::SmtpVerificationCodeDeliveryAdapter;

iam_application::verification_code_delivery_gateway_contract! {
    new_adapter: SmtpVerificationCodeDeliveryAdapter::new(&mailpit())
        .expect("invariante: los settings de Mailpit son válidos"),
    run: on_runtime,
    attributes: [ignore = "necesita Mailpit: TEST_SMTP_URL (tests/common/mod.rs)"],
}
