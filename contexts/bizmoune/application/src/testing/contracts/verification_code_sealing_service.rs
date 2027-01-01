//! Contrato de `VerificationCodeSealingService`: el comportamiento del que
//! dependen `IssueVerificationCodeWorkflow` (sella) y
//! `DeliverVerificationCodeSubscriber` (abre). Lo pasan el doble y todos los
//! adaptadores reales.
//!
//! El puerto no declara errores (ERR-3): cualquier falla es `Fault`. Que un
//! código sellado para una cuenta no abra para otra, o con otra clave, es
//! propio del adaptador con clave: lo prueba ese adaptador.

use super::super::super::ports::outbound::verification_code_sealing_service::VerificationCodeSealingService;
use bizmoune_domain::model::account::{
    account_id::AccountId, code_validation::CodeValidation, sealed_code::SealedCode,
};

fn account() -> AccountId {
    AccountId::new("id-contrato".to_string())
}

fn code(value: u32) -> CodeValidation {
    CodeValidation::new(value).expect("invariante: código de prueba válido")
}

/// Lo que se sella se abre con el mismo código (D48): así se entrega el que
/// se emitió.
pub async fn opens_what_it_sealed<S: VerificationCodeSealingService>(new_service: impl Fn() -> S) {
    let service = new_service();
    for value in [100_000, 424_242, 999_999] {
        let sealed = service
            .seal(&account(), &code(value))
            .await
            .expect("contrato: seal no falla con el adaptador sano");

        let opened = service
            .open(&account(), &sealed)
            .await
            .expect("contrato: abre lo que selló");

        assert_eq!(*opened.value(), value);
    }
}

/// Lo sellado no es el código en claro: el outbox no lo guarda como texto.
pub async fn the_sealed_bytes_do_not_show_the_code<S: VerificationCodeSealingService>(
    new_service: impl Fn() -> S,
) {
    let service = new_service();

    let sealed = service
        .seal(&account(), &code(424_242))
        .await
        .expect("contrato: seal no falla con el adaptador sano");

    let bytes = sealed.as_bytes();
    assert!(
        !bytes.windows(6).any(|window| window == b"424242"),
        "el código en claro no aparece"
    );
    assert!(
        !bytes
            .windows(4)
            .any(|window| window == 424_242u32.to_be_bytes()),
        "tampoco en binario"
    );
}

/// Bytes que no selló son un `Fault`, no un código cualquiera.
pub async fn what_it_did_not_seal_is_a_fault<S: VerificationCodeSealingService>(
    new_service: impl Fn() -> S,
) {
    let service = new_service();

    let result = service
        .open(
            &account(),
            &SealedCode::new(b"not sealed by this service".to_vec()),
        )
        .await;

    assert!(result.is_err(), "{result:?}");
}

/// Genera un `#[test]` por caso del contrato para un adaptador.
///
/// `run`: ejecuta el future de cada caso (`block_on` para el doble y el
/// adaptador AES-GCM, que responden sin E/S).
#[macro_export]
macro_rules! verification_code_sealing_service_contract {
    (new_service: $new_service:expr, run: $run:expr $(,)?) => {
        mod verification_code_sealing_service_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::verification_code_sealing_service as contract;

            #[test]
            fn opens_what_it_sealed() {
                ($run)(contract::opens_what_it_sealed(|| $new_service));
            }

            #[test]
            fn the_sealed_bytes_do_not_show_the_code() {
                ($run)(contract::the_sealed_bytes_do_not_show_the_code(|| {
                    $new_service
                }));
            }

            #[test]
            fn what_it_did_not_seal_is_a_fault() {
                ($run)(contract::what_it_did_not_seal_is_a_fault(|| $new_service));
            }
        }
    };
}
