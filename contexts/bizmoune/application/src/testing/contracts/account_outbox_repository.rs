//! Contrato de `AccountOutboxRepository` (D48), junto con la escritura de
//! `AccountRepository`: la cuenta y sus eventos pendientes se guardan juntos
//! o no se guarda ninguno. Por eso la fábrica da el par: el adaptador de las
//! cuentas y el de su outbox, sobre el mismo almacén. Lo pasan el doble con estado y todos los
//! adaptadores reales.
//!
//! Los puertos no declaran errores (ERR-3): cualquier falla es `Fault`. Que un
//! `Fault` a mitad de la escritura no deje la cuenta sin su evento (o al
//! revés) depende de la transacción de cada adaptador real: lo prueba ese
//! adaptador. Aquí, las respuestas que no guardan (`EmailTaken`,
//! `UsernameTaken`, `Stale` y los `Fault` del contrato) no dejan evento.
//!
//! Los casos son `async fn` (D12, R16b), y la fábrica también es async.

use super::super::super::ports::outbound::{
    account_outbox_repository::AccountOutboxRepository,
    account_repository::AccountRepository,
    dtos::{
        account_outbox_payloads::AccountOutboxEntry,
        account_payloads::{AccountInsertion, AccountSave},
    },
};
use bizmoune_domain::{
    events::{AccountEvent, VerificationCodeIssued},
    model::account::{
        Account, account_factory::AccountFactory, account_id::AccountId, code_digest::CodeDigest,
        hashed_password::HashedPassword, sealed_code::SealedCode,
    },
};
use std::{
    future::Future,
    time::{Duration, SystemTime},
};

const HASH: &str =
    "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

/// Un instante con microsegundos: la precisión que guarda un adaptador.
fn at(seconds: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH
        + Duration::from_secs(1_800_000_000 + seconds)
        + Duration::from_micros(123_456)
}

/// Bytes de un código sellado que no son todos iguales: un adaptador que los
/// recorte o los reordene no pasa.
fn sealed(seed: u8) -> SealedCode {
    SealedCode::new((0..34).map(|index| seed.wrapping_add(index)).collect())
}

fn digest(seed: u8) -> CodeDigest {
    CodeDigest::new([seed; CodeDigest::LEN])
}

/// Un alta nueva, con el evento de su código sellado con `seed`, emitido en
/// `at(0)`.
fn created(username: &str, seed: u8) -> Account {
    Account::create(
        AccountId::new(format!("id-{username}")),
        AccountFactory::draft(
            username.into(),
            format!("{username}@example.com"),
            "password123",
        )
        .expect("invariante: borrador de prueba válido"),
        HashedPassword::new(HASH.into()).expect("invariante: hash de prueba válido"),
        digest(seed),
        sealed(seed),
        at(0),
    )
}

/// El evento que registra `created(username, seed)`, o su renovación en
/// `when`.
fn issued(account: &Account, seed: u8, when: SystemTime) -> AccountEvent {
    AccountEvent::VerificationCodeIssued(VerificationCodeIssued {
        account_id: account.id().clone(),
        email: account.email().clone(),
        sealed_code: sealed(seed),
        issued_at: when,
    })
}

async fn insert(adapter: &impl AccountRepository, account: &Account) -> AccountInsertion {
    adapter
        .insert(account)
        .await
        .expect("contrato: insert no falla con el adaptador sano")
}

async fn save(adapter: &impl AccountRepository, account: &Account) -> AccountSave {
    adapter
        .save(account)
        .await
        .expect("contrato: save no falla con el adaptador sano")
}

async fn loaded(adapter: &impl AccountRepository, email: &str) -> Account {
    adapter
        .find_by_email(email)
        .await
        .expect("contrato: find_by_email no falla con el adaptador sano")
        .expect("contrato: la cuenta está guardada")
}

/// Lo que se puede tomar en `now`, con un plazo de un minuto, hasta 100.
/// Con datos que escribió el adaptador, todo se lee.
async fn claim(outbox: &impl AccountOutboxRepository, now: SystemTime) -> Vec<AccountOutboxEntry> {
    let claim = outbox
        .claim_due(now, now + Duration::from_secs(60), 100)
        .await
        .expect("contrato: claim_due no falla con el adaptador sano");
    assert_eq!(claim.unreadable, Vec::new());
    claim.entries
}

async fn mark_processed(outbox: &impl AccountOutboxRepository, id: u64, when: SystemTime) {
    outbox
        .mark_processed(id, when)
        .await
        .expect("contrato: mark_processed no falla con un id tomado");
}

async fn purge(outbox: &impl AccountOutboxRepository, before: SystemTime) -> u64 {
    outbox
        .purge_processed(before)
        .await
        .expect("contrato: purge_processed no falla con el adaptador sano")
}

/// Toma lo que hay en `now` y lo da por procesado: el outbox queda sin
/// pendientes.
async fn drain(adapter: &impl AccountOutboxRepository, now: SystemTime) {
    for entry in claim(adapter, now).await {
        mark_processed(adapter, entry.id, now).await;
    }
}

fn events(entries: &[AccountOutboxEntry]) -> Vec<AccountEvent> {
    entries.iter().map(|entry| entry.event.clone()).collect()
}

/// D48: el alta guarda la cuenta y el evento de su código juntos, igual a
/// como se registró, sin intentos todavía.
pub async fn an_insert_stores_the_account_and_its_event<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    let ana = created("ana", 7);

    assert_eq!(insert(&adapter, &ana).await, AccountInsertion::Inserted);

    let entries = claim(&outbox, at(1)).await;
    assert_eq!(events(&entries), vec![issued(&ana, 7, at(0))]);
    assert_eq!(entries[0].attempts, 0);
}

/// D48: un alta que no se guarda (otra cuenta tiene la clave) no deja evento.
pub async fn an_insert_with_a_taken_key_stores_no_event<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    let ana = created("ana", 7);
    insert(&adapter, &ana).await;
    drain(&outbox, at(1)).await;
    let taken_email = Account::create(
        AccountId::new("id-other".into()),
        AccountFactory::draft("other".into(), "ana@example.com".into(), "password123")
            .expect("invariante: borrador de prueba válido"),
        HashedPassword::new(HASH.into()).expect("invariante: hash de prueba válido"),
        digest(8),
        sealed(8),
        at(0),
    );
    let taken_username = Account::create(
        AccountId::new("id-other-2".into()),
        AccountFactory::draft("ana".into(), "other@example.com".into(), "password123")
            .expect("invariante: borrador de prueba válido"),
        HashedPassword::new(HASH.into()).expect("invariante: hash de prueba válido"),
        digest(9),
        sealed(9),
        at(0),
    );

    assert_eq!(
        insert(&adapter, &taken_email).await,
        AccountInsertion::EmailTaken
    );
    assert_eq!(
        insert(&adapter, &taken_username).await,
        AccountInsertion::UsernameTaken
    );

    assert_eq!(claim(&outbox, at(120)).await, Vec::new());
}

/// D48: un alta con un id repetido es `Fault` y no deja evento.
pub async fn an_insert_that_is_a_fault_stores_no_event<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    insert(&adapter, &created("ana", 7)).await;
    drain(&outbox, at(1)).await;
    let same_id = Account::create(
        AccountId::new("id-ana".into()),
        AccountFactory::draft("other".into(), "other@example.com".into(), "password123")
            .expect("invariante: borrador de prueba válido"),
        HashedPassword::new(HASH.into()).expect("invariante: hash de prueba válido"),
        digest(8),
        sealed(8),
        at(0),
    );

    assert!(adapter.insert(&same_id).await.is_err());

    assert_eq!(claim(&outbox, at(120)).await, Vec::new());
}

/// HEX-7.5: la cuenta guardada vuelve sin eventos pendientes: ya están en
/// el outbox, y no se escriben dos veces.
pub async fn the_loaded_account_has_no_pending_events<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, _outbox) = new_adapters().await;
    insert(&adapter, &created("ana", 7)).await;

    let ana = loaded(&adapter, "ana@example.com").await;

    assert!(ana.pending_events().is_empty());
}

/// D48: un `save` guarda la cuenta renovada y el evento del código nuevo
/// juntos, después de los anteriores.
pub async fn a_save_stores_the_account_and_its_event<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    let ana = created("ana", 7);
    insert(&adapter, &ana).await;
    let renewed = loaded(&adapter, "ana@example.com")
        .await
        .renew_code(digest(8), sealed(8), at(30))
        .expect("invariante: la cuenta sigue pendiente");

    assert_eq!(save(&adapter, &renewed).await, AccountSave::Saved);

    assert_eq!(
        events(&claim(&outbox, at(31)).await),
        vec![issued(&ana, 7, at(0)), issued(&ana, 8, at(30))]
    );
    assert!(
        loaded(&adapter, "ana@example.com")
            .await
            .pending_events()
            .is_empty()
    );
}

/// D48: un `save` que pierde (`Stale`) no guarda la cuenta ni su evento.
pub async fn a_stale_save_stores_no_event<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    insert(&adapter, &created("ana", 7)).await;
    drain(&outbox, at(1)).await;
    let copy = loaded(&adapter, "ana@example.com").await;
    let winner = copy
        .renew_code(digest(8), sealed(8), at(30))
        .expect("invariante: la cuenta sigue pendiente");
    let loser = copy
        .renew_code(digest(9), sealed(9), at(30))
        .expect("invariante: la cuenta sigue pendiente");
    assert_eq!(save(&adapter, &winner).await, AccountSave::Saved);

    assert_eq!(save(&adapter, &loser).await, AccountSave::Stale);

    assert_eq!(
        events(&claim(&outbox, at(120)).await),
        vec![issued(&winner, 8, at(30))]
    );
}

/// D48: un `save` que es `Fault` (un id desconocido) no deja evento.
pub async fn a_save_that_is_a_fault_stores_no_event<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    let unknown = created("ana", 7)
        .renew_code(digest(8), sealed(8), at(30))
        .expect("invariante: la cuenta sigue pendiente");

    assert!(adapter.save(&unknown).await.is_err());

    assert_eq!(claim(&outbox, at(120)).await, Vec::new());
}

/// En orden de escritura, y no más de `limit`: el resto queda para la
/// próxima vez.
pub async fn claim_due_answers_in_order_up_to_the_limit<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    let accounts = [created("ana", 1), created("bea", 2), created("cai", 3)];
    for account in &accounts {
        insert(&adapter, account).await;
    }

    let first = outbox
        .claim_due(at(1), at(61), 2)
        .await
        .expect("contrato: claim_due no falla con el adaptador sano")
        .entries;
    let rest = claim(&outbox, at(2)).await;

    assert_eq!(
        events(&first),
        vec![
            issued(&accounts[0], 1, at(0)),
            issued(&accounts[1], 2, at(0))
        ]
    );
    assert_eq!(events(&rest), vec![issued(&accounts[2], 3, at(0))]);
    assert!(first[0].id < first[1].id && first[1].id < rest[0].id);
}

/// Un evento tomado no vuelve a tomarse hasta que vence su plazo: así no se
/// entrega dos veces a la vez. Vencido el plazo sin respuesta (el proceso se
/// cayó), se vuelve a tomar: al menos una vez.
pub async fn a_claimed_event_is_due_again_only_after_its_lease<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    let ana = created("ana", 7);
    insert(&adapter, &ana).await;
    let claimed = claim(&outbox, at(1)).await;

    let during = claim(&outbox, at(60)).await;
    let after = claim(&outbox, at(61)).await;

    assert_eq!(events(&claimed), vec![issued(&ana, 7, at(0))]);
    assert_eq!(during, Vec::new());
    assert_eq!(after, claimed);
}

/// Un evento procesado no se vuelve a tomar nunca.
pub async fn a_processed_event_is_never_claimed_again<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    insert(&adapter, &created("ana", 7)).await;
    let claimed = claim(&outbox, at(1)).await;

    mark_processed(&outbox, claimed[0].id, at(2)).await;

    assert_eq!(claim(&outbox, at(3600)).await, Vec::new());
}

/// Procesar otra vez un evento ya procesado no falla ni lo cambia: con
/// varias instancias, o con un turno vencido, otra pudo procesarlo antes. Lo
/// mismo un reintento: no lo devuelve a la cola.
pub async fn a_processed_event_ignores_a_second_mark_and_a_retry<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    insert(&adapter, &created("ana", 7)).await;
    let claimed = claim(&outbox, at(1)).await;
    mark_processed(&outbox, claimed[0].id, at(2)).await;

    let marked_again = outbox.mark_processed(claimed[0].id, at(3)).await;
    let retried = outbox.schedule_retry(claimed[0].id, 1, at(2)).await;
    let set_aside = outbox.set_aside(claimed[0].id, "causa", at(3)).await;

    assert!(marked_again.is_ok(), "{marked_again:?}");
    assert!(retried.is_ok(), "{retried:?}");
    assert!(set_aside.is_ok(), "{set_aside:?}");
    assert_eq!(claim(&outbox, at(3600)).await, Vec::new());
    // Sigue procesado en `at(2)`: no lo cambió el segundo `mark_processed`,
    // y el `set_aside` no lo apartó (la purga no borraría uno apartado).
    assert_eq!(purge(&outbox, at(3)).await, 1);
}

/// Un evento apartado no se vuelve a tomar nunca, y procesarlo, reintentarlo
/// o apartarlo otra vez no falla ni lo cambia: otra instancia pudo
/// adelantarse. La purga no lo borra: queda para una persona.
pub async fn a_set_aside_event_is_never_claimed_again<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    insert(&adapter, &created("ana", 7)).await;
    let claimed = claim(&outbox, at(1)).await;

    outbox
        .set_aside(claimed[0].id, "dato corrupto: prueba", at(2))
        .await
        .expect("contrato: set_aside no falla con un id tomado");
    let marked = outbox.mark_processed(claimed[0].id, at(3)).await;
    let retried = outbox.schedule_retry(claimed[0].id, 1, at(3)).await;
    let set_aside_again = outbox.set_aside(claimed[0].id, "otra causa", at(3)).await;

    assert!(marked.is_ok(), "{marked:?}");
    assert!(retried.is_ok(), "{retried:?}");
    assert!(set_aside_again.is_ok(), "{set_aside_again:?}");
    assert_eq!(claim(&outbox, at(3600)).await, Vec::new());
    assert_eq!(purge(&outbox, at(1_000_000)).await, 0);
}

/// La purga borra los eventos procesados antes del corte, y solo esos: uno
/// procesado justo en el corte, y los pendientes, quedan.
pub async fn the_purge_deletes_only_the_events_processed_before_the_cutoff<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    let cai = created("cai", 3);
    for account in [created("ana", 1), created("bea", 2), cai.clone()] {
        insert(&adapter, &account).await;
    }
    let claimed = claim(&outbox, at(1)).await;
    mark_processed(&outbox, claimed[0].id, at(10)).await;
    mark_processed(&outbox, claimed[1].id, at(20)).await;

    let at_the_cutoff = purge(&outbox, at(20)).await;
    let again = purge(&outbox, at(20)).await;
    let after = purge(&outbox, at(21)).await;

    assert_eq!((at_the_cutoff, again, after), (1, 0, 1));
    assert_eq!(
        events(&claim(&outbox, at(3600)).await),
        vec![issued(&cai, 3, at(0))]
    );
}

/// Los números no se repiten después de una purga: uno nuevo es mayor que
/// cualquiera anterior, también que los borrados.
pub async fn ids_are_not_reused_after_a_purge<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    insert(&adapter, &created("ana", 1)).await;
    insert(&adapter, &created("bea", 2)).await;
    let claimed = claim(&outbox, at(1)).await;
    for entry in &claimed {
        mark_processed(&outbox, entry.id, at(2)).await;
    }
    assert_eq!(purge(&outbox, at(3)).await, 2);

    insert(&adapter, &created("cai", 3)).await;

    let after = claim(&outbox, at(4)).await;
    assert_eq!(after.len(), 1);
    assert!(
        claimed.iter().all(|entry| entry.id < after[0].id),
        "{claimed:?} {after:?}"
    );
}

/// Un evento que falló vuelve en su turno, con sus intentos, y no antes.
pub async fn a_retried_event_is_due_at_its_retry_time<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (adapter, outbox) = new_adapters().await;
    let ana = created("ana", 7);
    insert(&adapter, &ana).await;
    let claimed = claim(&outbox, at(1)).await;

    outbox
        .schedule_retry(claimed[0].id, 3, at(10))
        .await
        .expect("contrato: schedule_retry no falla con un id tomado");

    assert_eq!(claim(&outbox, at(9)).await, Vec::new());
    let again = claim(&outbox, at(10)).await;
    assert_eq!(events(&again), vec![issued(&ana, 7, at(0))]);
    assert_eq!(again[0].id, claimed[0].id);
    assert_eq!(again[0].attempts, 3);
}

/// Un id que el outbox no tiene es `Fault`, en las tres operaciones.
pub async fn an_unknown_id_is_a_fault<
    R: AccountRepository,
    O: AccountOutboxRepository,
    F: Future<Output = (R, O)>,
>(
    new_adapters: impl Fn() -> F,
) {
    let (_accounts, outbox) = new_adapters().await;

    assert!(outbox.mark_processed(4_242, at(10)).await.is_err());
    assert!(outbox.schedule_retry(4_242, 1, at(10)).await.is_err());
    assert!(outbox.set_aside(4_242, "causa", at(10)).await.is_err());
}

/// Genera un `#[test]` por caso del contrato de `AccountOutboxRepository`,
/// junto con el `AccountRepository` de las mismas cuentas.
///
/// - `new_adapters`: expresión que construye el par `(cuentas, outbox)`,
///   nuevo y vacío, sobre el mismo almacén, evaluada dentro de un future que
///   ejecuta `run` (puede esperar).
/// - `attributes` (opcional): atributos para cada test generado, como en
///   `account_repository_contract!`.
/// - `run`: cómo ejecutar cada future.
#[macro_export]
macro_rules! account_outbox_repository_contract {
    (new_adapters: $new_adapters:expr, run: $run:expr $(,)?) => {
        $crate::account_outbox_repository_contract! {
            new_adapters: $new_adapters,
            run: $run,
            attributes: [],
        }
    };
    (
        new_adapters: $new_adapters:expr,
        run: $run:expr,
        attributes: [$($attribute:meta),* $(,)?] $(,)?
    ) => {
        mod account_outbox_repository_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::account_outbox_repository as contract;

            #[test]
            $(#[$attribute])*
            fn an_insert_stores_the_account_and_its_event() {
                ($run)(contract::an_insert_stores_the_account_and_its_event(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn an_insert_with_a_taken_key_stores_no_event() {
                ($run)(contract::an_insert_with_a_taken_key_stores_no_event(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn an_insert_that_is_a_fault_stores_no_event() {
                ($run)(contract::an_insert_that_is_a_fault_stores_no_event(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn the_loaded_account_has_no_pending_events() {
                ($run)(contract::the_loaded_account_has_no_pending_events(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn a_save_stores_the_account_and_its_event() {
                ($run)(contract::a_save_stores_the_account_and_its_event(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn a_stale_save_stores_no_event() {
                ($run)(contract::a_stale_save_stores_no_event(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn a_save_that_is_a_fault_stores_no_event() {
                ($run)(contract::a_save_that_is_a_fault_stores_no_event(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn claim_due_answers_in_order_up_to_the_limit() {
                ($run)(contract::claim_due_answers_in_order_up_to_the_limit(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn a_claimed_event_is_due_again_only_after_its_lease() {
                ($run)(contract::a_claimed_event_is_due_again_only_after_its_lease(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn a_processed_event_is_never_claimed_again() {
                ($run)(contract::a_processed_event_is_never_claimed_again(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn a_processed_event_ignores_a_second_mark_and_a_retry() {
                ($run)(contract::a_processed_event_ignores_a_second_mark_and_a_retry(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn a_retried_event_is_due_at_its_retry_time() {
                ($run)(contract::a_retried_event_is_due_at_its_retry_time(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn a_set_aside_event_is_never_claimed_again() {
                ($run)(contract::a_set_aside_event_is_never_claimed_again(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn the_purge_deletes_only_the_events_processed_before_the_cutoff() {
                ($run)(contract::the_purge_deletes_only_the_events_processed_before_the_cutoff(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn ids_are_not_reused_after_a_purge() {
                ($run)(contract::ids_are_not_reused_after_a_purge(|| async { $new_adapters }));
            }

            #[test]
            $(#[$attribute])*
            fn an_unknown_id_is_a_fault() {
                ($run)(contract::an_unknown_id_is_a_fault(|| async { $new_adapters }));
            }
        }
    };
}
