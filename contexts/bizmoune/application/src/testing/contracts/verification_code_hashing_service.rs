//! Contrato de `VerificationCodeHashingService`: el comportamiento del que
//! dependen `RegisterAccount`, `ResendVerificationCode` y `VerifyAccount`.
//! Lo pasan el doble y todos los adaptadores reales.
//!
//! El puerto no declara errores (ERR-3): cualquier falla es `Fault`, así que no
//! hay casos por variante. Que otra clave u otra cuenta den otro digest es
//! propio del adaptador con clave (HMAC), no del doble: lo prueba ese
//! adaptador.

use super::super::super::ports::outbound::verification_code_hashing_service::VerificationCodeHashingService;
use bizmoune_domain::model::account::{account_id::AccountId, code_validation::CodeValidation};

fn account() -> AccountId {
    AccountId::new("id-contrato".to_string())
}

fn code(value: u32) -> CodeValidation {
    CodeValidation::new(value).expect("invariante: código de prueba válido")
}

/// El mismo código da el mismo digest, también en otra llamada: así el
/// código enviado se compara con el guardado (D24).
pub async fn the_same_code_gives_the_same_digest<S: VerificationCodeHashingService>(
    new_service: impl Fn() -> S,
) {
    let service = new_service();

    let first = service.hash(&account(), &code(123_456)).await;
    let second = service.hash(&account(), &code(123_456)).await;

    assert_eq!(
        first.expect("contrato: hash no falla con el adaptador sano"),
        second.expect("contrato: hash no falla con el adaptador sano")
    );
}

/// Códigos distintos dan digests distintos: si no, un código equivocado
/// confirmaría.
pub async fn different_codes_give_different_digests<S: VerificationCodeHashingService>(
    new_service: impl Fn() -> S,
) {
    let service = new_service();

    let digests = [
        service.hash(&account(), &code(100_000)).await,
        service.hash(&account(), &code(100_001)).await,
        service.hash(&account(), &code(999_999)).await,
    ]
    .map(|digest| digest.expect("contrato: hash no falla con el adaptador sano"));

    assert_ne!(digests[0], digests[1]);
    assert_ne!(digests[0], digests[2]);
    assert_ne!(digests[1], digests[2]);
}

/// Genera un `#[test]` por caso del contrato para un adaptador.
///
/// `run`: ejecuta el future de cada caso (`block_on` para el doble y el
/// adaptador HMAC, que responden sin E/S).
#[macro_export]
macro_rules! verification_code_hashing_service_contract {
    (new_service: $new_service:expr, run: $run:expr $(,)?) => {
        mod verification_code_hashing_service_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::verification_code_hashing_service as contract;

            #[test]
            fn the_same_code_gives_the_same_digest() {
                ($run)(contract::the_same_code_gives_the_same_digest(|| {
                    $new_service
                }));
            }

            #[test]
            fn different_codes_give_different_digests() {
                ($run)(contract::different_codes_give_different_digests(|| {
                    $new_service
                }));
            }
        }
    };
}
