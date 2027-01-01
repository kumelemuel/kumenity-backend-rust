//! Contrato de `VerificationCodeService`: el comportamiento del que depende
//! `RegisterAccount`. Lo pasan el doble y todos los adaptadores reales.
//!
//! El puerto no declara errores (ERR-3): cualquier falla es `Fault`, así que no
//! hay casos por variante. El rango del código lo asegura `CodeValidation`,
//! así que la batería no lo afirma (como `HashedPassword` en la de
//! `PasswordHashingService`, TDD-2.7).
//!
//! Nació con la forma async de la receta "Puerto todavía síncrono" (regla
//! «Baterías de contrato nuevas», en «5.1 Reglas transversales» del documento
//! vivo al cierre, `docs/harness-adoption/archive.md`): los casos son
//! `async fn` y la macro recibe `run`. Desde R23 el puerto devuelve `BoxFuture`
//! y lo esperan con `.await`.

use super::super::super::ports::outbound::verification_code_service::VerificationCodeService;

/// Un adaptador sano responde un código. Que tenga seis dígitos lo asegura
/// el tipo: `generate` responde un `CodeValidation`, que no admite otro rango.
pub async fn healthy_adapter_answers_a_code<S: VerificationCodeService>(
    new_service: impl Fn() -> S,
) {
    let service = new_service();

    let result = service.generate().await;

    assert!(result.is_ok(), "{result:?}");
}

/// Genera un `#[test]` por caso del contrato para un adaptador.
///
/// `run`: ejecuta el future de cada caso (`block_on` para el doble y el
/// adaptador de `rand`, que responden sin E/S).
#[macro_export]
macro_rules! verification_code_service_contract {
    (new_service: $new_service:expr, run: $run:expr $(,)?) => {
        mod verification_code_service_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::verification_code_service as contract;

            #[test]
            fn healthy_adapter_answers_a_code() {
                ($run)(contract::healthy_adapter_answers_a_code(|| $new_service));
            }
        }
    };
}
