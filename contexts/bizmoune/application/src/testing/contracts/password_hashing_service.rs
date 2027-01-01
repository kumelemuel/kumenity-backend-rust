//! Contrato de `PasswordHashingService`: el comportamiento del que dependen
//! `RegisterAccount` y `AuthenticateAccount`. Lo pasan los dobles y todos los
//! adaptadores reales.
//!
//! El puerto no declara errores (ERR-3): que la contraseña no coincida es una
//! respuesta (`Ok(false)`); un hash ilegible es una falla técnica (`Fault`).
//! Que el hash sea un `HashedPassword` lo asegura el tipo de `hash` (TDD-2.7).
//!
//! Los casos y los helpers son `async fn` y la macro recibe `run` (D12, R16b);
//! desde R23 el puerto devuelve `BoxFuture` y lo esperan con `.await`.

use super::super::super::ports::outbound::password_hashing_service::PasswordHashingService;
use bizmoune_domain::model::account::hashed_password::HashedPassword;

const PASSWORD: &str = "correct horse battery staple";
const ANOTHER: &str = "correct horse battery stapler";

async fn hash(service: &impl PasswordHashingService, password: &str) -> HashedPassword {
    service
        .hash(password)
        .await
        .expect("contrato: hash no falla con el adaptador sano")
}

async fn verify(
    service: &impl PasswordHashingService,
    password: &str,
    hashed: &HashedPassword,
) -> bool {
    service
        .verify(password, hashed)
        .await
        .expect("contrato: verify no falla con un hash que produjo el adaptador")
}

/// `verify` acepta la contraseña con la que se generó el hash, y solo esa.
pub async fn verify_accepts_the_hashed_password_and_rejects_another<S: PasswordHashingService>(
    new_service: impl Fn() -> S,
) {
    let service = new_service();
    let hashed = hash(&service, PASSWORD).await;

    assert!(
        verify(&service, PASSWORD, &hashed).await,
        "rechazó su contraseña"
    );
    assert!(
        !verify(&service, ANOTHER, &hashed).await,
        "aceptó otra contraseña"
    );
}

/// El hash no es la contraseña en claro.
pub async fn hash_is_not_the_password<S: PasswordHashingService>(new_service: impl Fn() -> S) {
    let service = new_service();

    assert_ne!(hash(&service, PASSWORD).await.value(), PASSWORD);
}

/// Un hash que el adaptador no puede leer es una falla técnica (un dato
/// persistido corrupto), no una contraseña incorrecta.
///
/// Desde R23, `verify` recibe un `HashedPassword`: el dato corrupto tiene el
/// largo que pide el tipo, pero no es el formato de ningún adaptador.
pub async fn corrupt_hash_is_a_fault<S: PasswordHashingService>(new_service: impl Fn() -> S) {
    let service = new_service();
    let corrupt = HashedPassword::new("not-a-hash".repeat(6))
        .expect("contrato: un texto de 60 caracteres es un HashedPassword");

    let result = service.verify(PASSWORD, &corrupt).await;

    assert!(result.is_err(), "{result:?}");
}

/// Un hash del propio adaptador al que le falta la última sección (un dato
/// persistido truncado) también es una falla técnica, aunque el formato se
/// pueda leer: no es una contraseña incorrecta.
pub async fn truncated_hash_is_a_fault<S: PasswordHashingService>(new_service: impl Fn() -> S) {
    let service = new_service();
    let hashed = hash(&service, PASSWORD).await;
    let (truncated, _) = hashed
        .value()
        .rsplit_once('$')
        .expect("contrato: el hash tiene secciones separadas por `$`");

    let truncated = HashedPassword::new(truncated.to_string())
        .expect("contrato: el hash truncado sigue teniendo el largo de un HashedPassword");

    let result = service.verify(PASSWORD, &truncated).await;

    assert!(result.is_err(), "{}: {result:?}", truncated.value());
}

/// Genera un `#[test]` por caso del contrato para un adaptador.
///
/// `run`: ejecuta el future de cada caso. `block_on` (sin runtime) para los
/// dobles; un runtime de tokio real para Argon2, que trabaja en el pool
/// bloqueante (`spawn_blocking`). El runtime lo pone el llamador: este crate no
/// depende de `tokio` (HEX-2).
#[macro_export]
macro_rules! password_hashing_service_contract {
    (new_service: $new_service:expr, run: $run:expr $(,)?) => {
        mod password_hashing_service_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::password_hashing_service as contract;

            #[test]
            fn verify_accepts_the_hashed_password_and_rejects_another() {
                ($run)(
                    contract::verify_accepts_the_hashed_password_and_rejects_another(|| {
                        $new_service
                    }),
                );
            }

            #[test]
            fn hash_is_not_the_password() {
                ($run)(contract::hash_is_not_the_password(|| $new_service));
            }

            #[test]
            fn corrupt_hash_is_a_fault() {
                ($run)(contract::corrupt_hash_is_a_fault(|| $new_service));
            }

            #[test]
            fn truncated_hash_is_a_fault() {
                ($run)(contract::truncated_hash_is_a_fault(|| $new_service));
            }
        }
    };
}
