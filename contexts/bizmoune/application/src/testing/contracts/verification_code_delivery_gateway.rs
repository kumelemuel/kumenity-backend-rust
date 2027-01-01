//! Contrato de `VerificationCodeDeliveryGateway`: el comportamiento del que
//! depende `RegisterAccount`. Lo pasan el doble y todos los adaptadores reales.
//!
//! El puerto no declara errores (ERR-3): cualquier falla es `Fault`, así que no
//! hay casos por variante. Que el código llegue de verdad al destinatario no
//! se puede afirmar a través del puerto: lo afirma la batería propia de cada
//! adaptador real contra su tecnología (en el de SMTP, contra Mailpit).
//!
//! Los casos son `async fn` y la fábrica también, para que un adaptador con
//! E/S real se cree dentro de `run`.

use super::super::super::ports::outbound::verification_code_delivery_gateway::VerificationCodeDeliveryGateway;
use bizmoune_domain::model::account::{code_validation::CodeValidation, email::Email};
use std::future::Future;

fn email(value: &str) -> Email {
    Email::new(value.into()).expect("invariante: email de prueba válido")
}

fn code(value: u32) -> CodeValidation {
    CodeValidation::new(value).expect("invariante: código de prueba válido")
}

async fn deliver(adapter: &impl VerificationCodeDeliveryGateway, to: &str, value: u32) {
    let outcome = adapter.deliver(&email(to), &code(value)).await;
    assert!(
        outcome.is_ok(),
        "contrato: un adaptador sano entrega el código: {outcome:?}"
    );
}

/// Un adaptador sano entrega un código sin fallar.
pub async fn healthy_adapter_delivers_a_code<
    G: VerificationCodeDeliveryGateway,
    F: Future<Output = G>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    deliver(&adapter, "ana@example.com", 123_456).await;
}

/// Entregar otra vez al mismo email no es un error: el reenvío (trabajo 2b)
/// entrega un código nuevo a una cuenta que ya recibió uno.
pub async fn delivers_again_to_the_same_email<
    G: VerificationCodeDeliveryGateway,
    F: Future<Output = G>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    deliver(&adapter, "ana@example.com", 123_456).await;
    deliver(&adapter, "ana@example.com", 654_321).await;
}

/// Genera un `#[test]` por caso del contrato de
/// `VerificationCodeDeliveryGateway`.
///
/// - `new_adapter`: expresión que construye un adaptador nuevo; se evalúa
///   dentro de un future que ejecuta `run`.
/// - `attributes` (opcional): atributos para cada test generado. Una batería
///   contra un servidor real lleva `attributes: [ignore = "…"]`.
/// - `run`: cómo ejecutar cada future (`block_on` para el doble, un runtime
///   real para un adaptador con E/S).
#[macro_export]
macro_rules! verification_code_delivery_gateway_contract {
    (new_adapter: $new_adapter:expr, run: $run:expr $(,)?) => {
        $crate::verification_code_delivery_gateway_contract! {
            new_adapter: $new_adapter,
            run: $run,
            attributes: [],
        }
    };
    (
        new_adapter: $new_adapter:expr,
        run: $run:expr,
        attributes: [$($attribute:meta),* $(,)?] $(,)?
    ) => {
        mod verification_code_delivery_gateway_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::verification_code_delivery_gateway as contract;

            #[test]
            $(#[$attribute])*
            fn healthy_adapter_delivers_a_code() {
                ($run)(contract::healthy_adapter_delivers_a_code(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn delivers_again_to_the_same_email() {
                ($run)(contract::delivers_again_to_the_same_email(|| async { $new_adapter }));
            }
        }
    };
}
