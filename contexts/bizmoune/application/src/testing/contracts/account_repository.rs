//! Contrato de `AccountRepository`: el comportamiento del que dependen los
//! handlers. Lo pasan el doble con estado y todos los adaptadores reales.
//!
//! El puerto no declara errores (ERR-3): cualquier falla es `Fault`, así que no
//! hay casos por variante ni escenarios de la fábrica para provocarlas. Las
//! respuestas de `insert` (`AccountInsertion`) tienen un caso cada una, y la
//! unicidad, uno de altas concurrentes (PER-3). Toda cuenta entra por
//! `insert`; `save` solo actualiza, y solo si la versión de la cuenta sigue
//! siendo la guardada (D26): `Saved` o `Stale`, con un caso cada una y uno de
//! guardados concurrentes.
//!
//! Los casos y los helpers son `async fn` (D12, R16b); la fábrica también es
//! async, para que un adaptador con IO real cree su pool dentro de `run`.

use super::super::super::ports::outbound::{
    account_repository::AccountRepository,
    dtos::account_payloads::{AccountInsertion, AccountSave},
};
use bizmoune_domain::model::account::{
    Account,
    account_id::AccountId,
    account_status::AccountStatus,
    code_digest::CodeDigest,
    email::Email,
    hashed_password::HashedPassword,
    pending_code::{MAX_FAILED_ATTEMPTS, PendingCode},
    username::Username,
};
use std::{
    future::Future,
    time::{Duration, SystemTime},
};

const HASH: &str =
    "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

/// Un digest de prueba: 32 bytes que no son todos iguales, para que un
/// adaptador que los reordene o los recorte no pase.
fn digest(seed: u8) -> CodeDigest {
    let mut bytes = [0; CodeDigest::LEN];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = seed.wrapping_add(u8::try_from(index).expect("invariante: 32 cabe en u8"));
    }
    CodeDigest::new(bytes)
}

/// Un instante con microsegundos: la precisión que guarda un adaptador
/// (Postgres guarda microsegundos), sin nanosegundos que perder.
fn issued_at(seconds: u64, micros: u32) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds) + Duration::from_micros(micros.into())
}

fn pending(seed: u8, issued_at: SystemTime, failed_attempts: u8) -> AccountStatus {
    AccountStatus::Registered {
        pending: PendingCode::restore(digest(seed), issued_at, failed_attempts),
    }
}

fn registered() -> AccountStatus {
    pending(1, issued_at(1_800_000_000, 0), 0)
}

fn account_with(id: &str, username: &str, email: &str, status: AccountStatus) -> Account {
    Account::restore(
        AccountId::new(id.into()),
        Username::new(username.into()).expect("invariante: username de prueba válido"),
        Email::new(email.into()).expect("invariante: email de prueba válido"),
        HashedPassword::new(HASH.into()).expect("invariante: hash de prueba válido"),
        status,
        0,
    )
}

fn account_with_id(id: &str, username: &str, email: &str) -> Account {
    account_with(id, username, email, registered())
}

fn account(username: &str, email: &str) -> Account {
    // Distinct per username, so each account of a case has its own id.
    account_with_id(&format!("id-{}", username.trim()), username, email)
}

type Snapshot = (AccountId, Username, Email, HashedPassword, AccountStatus);

/// `Account` no implementa `PartialEq`: se compara por lo que expone.
fn snapshot(account: &Account) -> Snapshot {
    (
        account.id().clone(),
        account.username().clone(),
        account.email().clone(),
        account.password().clone(),
        *account.status(),
    )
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

async fn by_email(adapter: &impl AccountRepository, value: &str) -> Option<Snapshot> {
    adapter
        .find_by_email(value)
        .await
        .expect("contrato: find_by_email no falla con el adaptador sano")
        .as_ref()
        .map(snapshot)
}

/// La versión con la que se carga la cuenta del email, si existe.
async fn version_of(adapter: &impl AccountRepository, value: &str) -> Option<u64> {
    adapter
        .find_by_email(value)
        .await
        .expect("contrato: find_by_email no falla con el adaptador sano")
        .map(|account| account.version())
}

async fn by_username(adapter: &impl AccountRepository, value: &str) -> Option<Snapshot> {
    let username = Username::new(value.into()).expect("invariante: username de prueba válido");
    adapter
        .find_by_username(&username)
        .await
        .expect("contrato: find_by_username no falla con el adaptador sano")
        .as_ref()
        .map(snapshot)
}

/// Lo que se da de alta se encuentra por su email, igual a como se guardó.
pub async fn finds_by_email_what_was_inserted<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let inserted = account("ana", "ana@example.com");

    insert(&adapter, &inserted).await;

    assert_eq!(
        by_email(&adapter, "ana@example.com").await,
        Some(snapshot(&inserted))
    );
}

/// Lo que se da de alta se encuentra por su username, igual a como se guardó.
pub async fn finds_by_username_what_was_inserted<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let inserted = account("ana", "ana@example.com");

    insert(&adapter, &inserted).await;

    assert_eq!(
        by_username(&adapter, "ana").await,
        Some(snapshot(&inserted))
    );
}

/// Un alta nace con la versión 0, y se encuentra con esa versión (D26).
pub async fn finds_an_inserted_account_at_version_zero<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &account("ana", "ana@example.com")).await;

    assert_eq!(version_of(&adapter, "ana@example.com").await, Some(0));
}

/// "No existe" no es un error: `find_by_email` devuelve `None` (ERR-1).
pub async fn unknown_email_is_none_not_an_error<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    assert_eq!(by_email(&adapter, "ana@example.com").await, None);
}

/// "No existe" no es un error: `find_by_username` devuelve `None` (ERR-1).
pub async fn unknown_username_is_none_not_an_error<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    assert_eq!(by_username(&adapter, "ana").await, None);
}

/// El email se compara entero: ni prefijo ni extensión de uno guardado.
pub async fn find_by_email_matches_the_whole_email<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &account("ana", "ana@example.com")).await;

    assert_eq!(by_email(&adapter, "ana@example").await, None);
    assert_eq!(by_email(&adapter, "ana@example.com.ar").await, None);
}

/// El username se compara entero: ni prefijo ni extensión de uno guardado.
pub async fn find_by_username_matches_the_whole_username<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &account("anabel", "anabel@example.com")).await;

    assert_eq!(by_username(&adapter, "ana").await, None);
    assert_eq!(by_username(&adapter, "anabella").await, None);
}

/// La normalización es de los value objects, no del adaptador: una cuenta
/// creada con `Email` y `Username` de una entrada con mayúsculas y espacios se
/// encuentra con el valor normalizado de otra entrada equivalente. Es la
/// búsqueda que hace el alta (HEX-7.1).
pub async fn finds_by_the_normalized_email_and_username<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let inserted = account("  ana ", " Ana@Example.COM ");
    insert(&adapter, &inserted).await;

    let email = Email::new("ANA@example.com".into()).expect("invariante: email de prueba válido");
    let username = Username::new(" ana".into()).expect("invariante: username de prueba válido");

    assert_eq!(
        by_email(&adapter, email.value()).await,
        Some(snapshot(&inserted))
    );
    assert_eq!(
        by_username(&adapter, username.value()).await,
        Some(snapshot(&inserted))
    );
}

/// El username se busca por su clave canónica (D13 b): cualquier combinación
/// de mayúsculas encuentra la cuenta, y la cuenta conserva la forma con la que
/// se escribió al registrarse.
pub async fn finds_by_the_username_key_and_keeps_the_written_form<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let inserted = account("Ana", "ana@example.com");
    insert(&adapter, &inserted).await;

    for casing in ["Ana", "ana", "ANA", "aNa"] {
        let found = by_username(&adapter, casing).await;

        assert_eq!(found, Some(snapshot(&inserted)), "{casing:?}");
        assert_eq!(
            found
                .map(|(_, username, ..)| username.value().clone())
                .as_deref(),
            Some("Ana"),
            "{casing:?}"
        );
    }
}

/// La clave es la de `Username::key()`, calculada en el dominio (D33: compone
/// los acentos descompuestos, pasa a las minúsculas de Unicode y pliega «ß»
/// en «ss»), no con las funciones del motor: un username no ASCII se
/// encuentra en otras mayúsculas, y un `_` es un carácter, no un comodín. Un
/// adaptador que
/// delegue la comparación en `lower()` con una collation sin Unicode, o en
/// `ILIKE`, no pasa este caso.
pub async fn compares_the_username_key_by_unicode_lowercase_and_literally<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let nandu = account("Ñandú", "nandu@example.com");
    insert(&adapter, &nandu).await;
    insert(&adapter, &account("ana_b", "ana_b@example.com")).await;

    assert_eq!(by_username(&adapter, "ÑANDÚ").await, Some(snapshot(&nandu)));
    assert_eq!(by_username(&adapter, "ñandú").await, Some(snapshot(&nandu)));
    assert_eq!(by_username(&adapter, "ANAXB").await, None);
}

/// Con varias cuentas, cada email y cada username encuentran la suya.
pub async fn finds_each_account_by_its_own_email_and_username<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let ana = account("ana", "ana@example.com");
    let bea = account("bea", "bea@example.com");
    insert(&adapter, &ana).await;
    insert(&adapter, &bea).await;

    assert_eq!(
        by_email(&adapter, "ana@example.com").await,
        Some(snapshot(&ana))
    );
    assert_eq!(
        by_email(&adapter, "bea@example.com").await,
        Some(snapshot(&bea))
    );
    assert_eq!(by_username(&adapter, "ana").await, Some(snapshot(&ana)));
    assert_eq!(by_username(&adapter, "bea").await, Some(snapshot(&bea)));
}

/// Un alta con email y username libres responde `Inserted`.
pub async fn insert_with_free_keys_is_inserted<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    assert_eq!(
        insert(&adapter, &account("ana", "ana@example.com")).await,
        AccountInsertion::Inserted
    );
}

/// Un alta con un email ocupado responde `EmailTaken` y no guarda nada: la
/// cuenta que ya tenía el email sigue intacta.
pub async fn insert_with_a_taken_email_is_email_taken<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = account("ana", "ana@example.com");
    insert(&adapter, &first).await;

    assert_eq!(
        insert(&adapter, &account("bea", "ana@example.com")).await,
        AccountInsertion::EmailTaken
    );
    assert_eq!(by_username(&adapter, "bea").await, None);
    assert_eq!(
        by_email(&adapter, "ana@example.com").await,
        Some(snapshot(&first))
    );
}

/// Un alta con un username ocupado, en cualquier combinación de mayúsculas
/// Unicode, responde `UsernameTaken` y no guarda nada.
pub async fn insert_with_a_taken_username_key_is_username_taken<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = account("Ñandú", "nandu@example.com");
    insert(&adapter, &first).await;

    for (id, casing) in [("id-2", "Ñandú"), ("id-3", "ñANDÚ")] {
        assert_eq!(
            insert(&adapter, &account_with_id(id, casing, "otro@example.com")).await,
            AccountInsertion::UsernameTaken,
            "{casing:?}"
        );
    }
    assert_eq!(by_email(&adapter, "otro@example.com").await, None);
    assert_eq!(by_username(&adapter, "ñandú").await, Some(snapshot(&first)));
}

/// Si chocan el email y el username, la respuesta es cualquiera de las dos, y
/// no se guarda nada.
pub async fn insert_with_both_keys_taken_names_one_of_them<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = account("ana", "ana@example.com");
    insert(&adapter, &first).await;

    let outcome = insert(&adapter, &account_with_id("id-2", "ANA", "ana@example.com")).await;

    assert!(
        matches!(
            outcome,
            AccountInsertion::EmailTaken | AccountInsertion::UsernameTaken
        ),
        "{outcome:?}"
    );
    assert_eq!(by_username(&adapter, "ana").await, Some(snapshot(&first)));
}

/// Un id repetido no es una respuesta del almacén: es el generador de ids
/// roto, como una clave primaria violada. Es `Fault` y no reemplaza nada.
pub async fn insert_with_an_existing_id_is_a_fault<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = account_with_id("acc-1", "ana", "ana@example.com");
    insert(&adapter, &first).await;

    let outcome = adapter
        .insert(&account_with_id("acc-1", "bea", "bea@example.com"))
        .await;

    assert!(
        outcome.is_err(),
        "contrato: un id repetido es Fault: {outcome:?}"
    );
    assert_eq!(by_email(&adapter, "bea@example.com").await, None);
    assert_eq!(
        by_email(&adapter, "ana@example.com").await,
        Some(snapshot(&first))
    );
}

/// `save` actualiza la cuenta con el mismo id (la verificación la pasa a
/// `Active`): no la duplica ni deja visible el estado anterior.
pub async fn save_replaces_the_account_with_the_same_id<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(
        &adapter,
        &account_with_id("acc-1", "ana", "ana@example.com"),
    )
    .await;
    let active = account_with("acc-1", "ana", "ana@example.com", AccountStatus::Active);

    assert_eq!(save(&adapter, &active).await, AccountSave::Saved);
    assert_eq!(
        by_email(&adapter, "ana@example.com").await,
        Some(snapshot(&active))
    );
    assert_eq!(by_username(&adapter, "ana").await, Some(snapshot(&active)));
}

/// `save` no cambia el email: es una clave única, y cambiarla pasaría por alto
/// la unicidad que garantiza `insert` (PER-3). Un `save` con otro email es un
/// invariante roto del llamador: `Fault`, sin cambiar nada.
pub async fn save_with_another_email_is_a_fault<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let stored = account_with_id("acc-1", "ana", "ana@example.com");
    insert(&adapter, &stored).await;

    let outcome = adapter
        .save(&account_with(
            "acc-1",
            "ana",
            "bea@example.com",
            AccountStatus::Active,
        ))
        .await;

    assert!(
        outcome.is_err(),
        "contrato: cambiar el email en save es Fault: {outcome:?}"
    );
    assert_eq!(
        by_email(&adapter, "ana@example.com").await,
        Some(snapshot(&stored))
    );
    assert_eq!(by_email(&adapter, "bea@example.com").await, None);
}

/// `save` no cambia el username, tampoco solo en mayúsculas: es una clave
/// única (PER-3). Un `save` con otro username es `Fault`, sin cambiar nada.
pub async fn save_with_another_username_is_a_fault<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let stored = account_with_id("acc-1", "ana", "ana@example.com");
    insert(&adapter, &stored).await;

    let outcome = adapter
        .save(&account_with(
            "acc-1",
            "Ana",
            "ana@example.com",
            AccountStatus::Active,
        ))
        .await;

    assert!(
        outcome.is_err(),
        "contrato: cambiar el username en save es Fault: {outcome:?}"
    );
    assert_eq!(by_username(&adapter, "ana").await, Some(snapshot(&stored)));
}

/// `save` solo actualiza: con un id desconocido es un invariante roto del
/// llamador (una cuenta entra por `insert`), así que es `Fault` y no crea
/// nada (D26).
pub async fn save_of_an_unknown_id_is_a_fault<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    let outcome = adapter.save(&account("ana", "ana@example.com")).await;

    assert!(
        outcome.is_err(),
        "contrato: save de un id desconocido es Fault: {outcome:?}"
    );
    assert_eq!(by_email(&adapter, "ana@example.com").await, None);
    assert_eq!(by_username(&adapter, "ana").await, None);
}

/// La cuenta del email, como la carga el adaptador (con su versión).
async fn load(adapter: &impl AccountRepository, value: &str) -> Account {
    adapter
        .find_by_email(value)
        .await
        .expect("contrato: find_by_email no falla con el adaptador sano")
        .expect("invariante: la cuenta del caso está guardada")
}

/// `account` con otro estado y la misma versión: lo que guardaría un caso de
/// uso después de cambiarla.
fn changed(account: &Account, status: AccountStatus) -> Account {
    Account::restore(
        account.id().clone(),
        account.username().clone(),
        account.email().clone(),
        account.password().clone(),
        status,
        account.version(),
    )
}

/// Guardar con la versión vigente responde `Saved` y sube la versión
/// guardada en 1; la cuenta recargada se guarda otra vez (D26).
pub async fn save_with_the_current_version_is_saved_and_bumps_it<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &account("ana", "ana@example.com")).await;
    let loaded = load(&adapter, "ana@example.com").await;
    let active = changed(&loaded, AccountStatus::Active);

    assert_eq!(save(&adapter, &active).await, AccountSave::Saved);
    let reloaded = load(&adapter, "ana@example.com").await;
    assert_eq!(snapshot(&reloaded), snapshot(&active));
    assert_eq!(reloaded.version(), loaded.version() + 1);

    assert_eq!(save(&adapter, &reloaded).await, AccountSave::Saved);
    assert_eq!(
        version_of(&adapter, "ana@example.com").await,
        Some(loaded.version() + 2)
    );
}

/// Dos copias cargadas de la misma versión: la primera que se guarda
/// responde `Saved`, y la segunda, `Stale`, sin guardar nada (D26).
pub async fn save_of_a_stale_copy_is_stale<R: AccountRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &account("ana", "ana@example.com")).await;
    let first = load(&adapter, "ana@example.com").await;
    let second = load(&adapter, "ana@example.com").await;
    let first = changed(&first, AccountStatus::Active);
    let second = changed(&second, pending(9, issued_at(1_800_000_600, 0), 0));

    assert_eq!(save(&adapter, &first).await, AccountSave::Saved);
    assert_eq!(save(&adapter, &second).await, AccountSave::Stale);

    let stored = load(&adapter, "ana@example.com").await;
    assert_eq!(snapshot(&stored), snapshot(&first));
    assert_eq!(stored.version(), first.version() + 1);
}

/// El código pendiente sobrevive al alta y a cada `save` tal como se dio:
/// el digest (sus 32 bytes, en orden), el momento de emisión (con sus
/// microsegundos) y los intentos fallidos (D24, D25). Un `save` con un
/// intento más lo guarda, y uno con un código nuevo reemplaza los tres.
pub async fn the_pending_code_survives_insert_and_save<
    R: AccountRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let inserted = account_with(
        "acc-1",
        "ana",
        "ana@example.com",
        pending(3, issued_at(1_800_000_000, 123_456), 0),
    );
    insert(&adapter, &inserted).await;
    assert_eq!(
        by_email(&adapter, "ana@example.com").await,
        Some(snapshot(&inserted))
    );

    // El máximo del dominio (D25): un esquema que admita menos lo rechaza.
    let failed = changed(
        &load(&adapter, "ana@example.com").await,
        pending(3, issued_at(1_800_000_000, 123_456), MAX_FAILED_ATTEMPTS),
    );
    assert_eq!(save(&adapter, &failed).await, AccountSave::Saved);
    assert_eq!(
        by_email(&adapter, "ana@example.com").await,
        Some(snapshot(&failed))
    );

    let renewed = changed(
        &load(&adapter, "ana@example.com").await,
        pending(200, issued_at(1_800_003_600, 999_999), 0),
    );
    assert_eq!(save(&adapter, &renewed).await, AccountSave::Saved);
    assert_eq!(
        by_email(&adapter, "ana@example.com").await,
        Some(snapshot(&renewed))
    );
    assert_eq!(by_username(&adapter, "ana").await, Some(snapshot(&renewed)));
}

/// Cuántas tareas guardan a la vez en cada ronda del caso concurrente de
/// `save`.
pub const SAVERS: usize = 8;

fn race_email(round: usize) -> String {
    format!("save-race-{round}@example.com")
}

/// Prepara una ronda del caso concurrente de `save`: da de alta su cuenta y
/// devuelve la copia cargada que todas las tareas van a guardar.
pub async fn load_for_a_save_race<R: AccountRepository>(adapter: &R, round: usize) -> Account {
    let email = race_email(round);
    insert(
        adapter,
        &account_with_id(
            &format!("acc-save-{round}"),
            &format!("saver-{round}"),
            &email,
        ),
    )
    .await;
    changed(&load(adapter, &email).await, AccountStatus::Active)
}

/// Una tarea del caso concurrente de `save`.
pub async fn race_to_save<R: AccountRepository>(adapter: &R, account: &Account) -> AccountSave {
    save(adapter, account).await
}

/// En una ronda, exactamente una tarea responde `Saved` y las demás,
/// `Stale`; la versión guardada subió una sola vez.
pub async fn one_save_wins<R: AccountRepository>(
    adapter: &R,
    round: usize,
    loaded: &Account,
    outcomes: &[AccountSave],
) {
    assert_eq!(outcomes.len(), SAVERS);
    assert_eq!(
        outcomes
            .iter()
            .filter(|o| **o == AccountSave::Saved)
            .count(),
        1,
        "contrato: un solo save gana en la ronda {round}: {outcomes:?}"
    );
    assert!(
        outcomes
            .iter()
            .all(|o| matches!(o, AccountSave::Saved | AccountSave::Stale)),
        "{outcomes:?}"
    );
    assert_eq!(
        version_of(adapter, &race_email(round)).await,
        Some(loaded.version() + 1),
        "contrato: la versión de la ronda {round} subió una vez"
    );
}

/// Cuántos hilos compiten por una misma clave en cada ronda del caso
/// concurrente.
pub const CONTENDERS: usize = 8;

/// Rondas del caso concurrente. Las pares compiten por el email y las impares
/// por el username: una carrera que se pierde a veces se ve en alguna ronda.
pub const ROUNDS: usize = 20;

fn contender_id(round: usize, contender: usize) -> String {
    format!("acc-{round}-{contender}")
}

/// La cuenta de un competidor: id propio; la clave en disputa es la de la
/// ronda, la otra es propia.
fn contender_account(round: usize, contender: usize) -> Account {
    let (username, email) = if round % 2 == 0 {
        (
            format!("user-{round}-{contender}"),
            format!("race-{round}@example.com"),
        )
    } else {
        (
            format!("race-{round}"),
            format!("user-{round}-{contender}@example.com"),
        )
    };
    account_with_id(&contender_id(round, contender), &username, &email)
}

/// Un competidor del caso concurrente.
pub async fn contend_for_a_key<R: AccountRepository>(
    adapter: &R,
    round: usize,
    contender: usize,
) -> AccountInsertion {
    insert(adapter, &contender_account(round, contender)).await
}

/// En una ronda, exactamente un competidor guarda; los demás ven la clave de
/// la ronda tomada. Devuelve el índice del ganador.
pub fn one_contender_wins(round: usize, outcomes: &[AccountInsertion]) -> usize {
    let taken = if round % 2 == 0 {
        AccountInsertion::EmailTaken
    } else {
        AccountInsertion::UsernameTaken
    };
    let winners: Vec<usize> = outcomes
        .iter()
        .enumerate()
        .filter(|(_, o)| **o == AccountInsertion::Inserted)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        winners.len(),
        1,
        "contrato: un solo alta gana la clave en la ronda {round}: {outcomes:?}"
    );
    assert!(
        outcomes
            .iter()
            .all(|o| *o == AccountInsertion::Inserted || *o == taken),
        "contrato: los perdedores de la ronda {round} ven {taken:?}: {outcomes:?}"
    );
    assert_eq!(outcomes.len(), CONTENDERS);
    winners[0]
}

/// Después de la ronda, la clave es del ganador.
pub async fn the_key_belongs_to_the_winner<R: AccountRepository>(
    adapter: &R,
    round: usize,
    winner: usize,
) {
    let found = if round % 2 == 0 {
        by_email(adapter, &format!("race-{round}@example.com")).await
    } else {
        by_username(adapter, &format!("race-{round}")).await
    };
    assert_eq!(
        found.map(|(id, ..)| id.as_str().to_string()),
        Some(contender_id(round, winner)),
        "contrato: la clave de la ronda {round} es del ganador"
    );
}

/// Genera un `#[test]` por caso del contrato de `AccountRepository`.
///
/// - `new_adapter`: expresión que construye un adaptador nuevo y vacío. Se
///   evalúa en un módulo hijo del que invoca la macro (`use super::*`), y
///   siempre dentro de un future que ejecuta `run`: puede esperar (`.await`),
///   y un adaptador con IO real crea ahí su pool, en su runtime.
/// - `attributes` (opcional): atributos para cada test generado. Una batería
///   contra una base real lleva `attributes: [ignore = "…"]` y corre con
///   `-- --ignored`.
/// - `run`: cómo ejecutar cada future (`block_on` para el doble y el adaptador
///   en memoria, o un runtime real). El caso concurrente lo llama desde varios
///   hilos a la vez.
///
/// Un caso nuevo se agrega aquí y como `async fn` arriba.
#[macro_export]
macro_rules! account_repository_contract {
    (new_adapter: $new_adapter:expr, run: $run:expr $(,)?) => {
        $crate::account_repository_contract! {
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
        mod account_repository_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::account_repository as contract;

            #[test]
            $(#[$attribute])*
            fn finds_by_email_what_was_inserted() {
                ($run)(contract::finds_by_email_what_was_inserted(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn finds_by_username_what_was_inserted() {
                ($run)(contract::finds_by_username_what_was_inserted(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn finds_an_inserted_account_at_version_zero() {
                ($run)(contract::finds_an_inserted_account_at_version_zero(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn unknown_email_is_none_not_an_error() {
                ($run)(contract::unknown_email_is_none_not_an_error(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn unknown_username_is_none_not_an_error() {
                ($run)(contract::unknown_username_is_none_not_an_error(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn find_by_email_matches_the_whole_email() {
                ($run)(contract::find_by_email_matches_the_whole_email(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn find_by_username_matches_the_whole_username() {
                ($run)(contract::find_by_username_matches_the_whole_username(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn finds_by_the_normalized_email_and_username() {
                ($run)(contract::finds_by_the_normalized_email_and_username(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn finds_by_the_username_key_and_keeps_the_written_form() {
                ($run)(contract::finds_by_the_username_key_and_keeps_the_written_form(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn compares_the_username_key_by_unicode_lowercase_and_literally() {
                ($run)(contract::compares_the_username_key_by_unicode_lowercase_and_literally(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn finds_each_account_by_its_own_email_and_username() {
                ($run)(contract::finds_each_account_by_its_own_email_and_username(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_free_keys_is_inserted() {
                ($run)(contract::insert_with_free_keys_is_inserted(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_a_taken_email_is_email_taken() {
                ($run)(contract::insert_with_a_taken_email_is_email_taken(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_a_taken_username_key_is_username_taken() {
                ($run)(contract::insert_with_a_taken_username_key_is_username_taken(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_both_keys_taken_names_one_of_them() {
                ($run)(contract::insert_with_both_keys_taken_names_one_of_them(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_an_existing_id_is_a_fault() {
                ($run)(contract::insert_with_an_existing_id_is_a_fault(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn save_replaces_the_account_with_the_same_id() {
                ($run)(contract::save_replaces_the_account_with_the_same_id(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn save_with_another_email_is_a_fault() {
                ($run)(contract::save_with_another_email_is_a_fault(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn save_with_another_username_is_a_fault() {
                ($run)(contract::save_with_another_username_is_a_fault(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn save_of_an_unknown_id_is_a_fault() {
                ($run)(contract::save_of_an_unknown_id_is_a_fault(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn save_with_the_current_version_is_saved_and_bumps_it() {
                ($run)(contract::save_with_the_current_version_is_saved_and_bumps_it(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn the_pending_code_survives_insert_and_save() {
                ($run)(contract::the_pending_code_survives_insert_and_save(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn save_of_a_stale_copy_is_stale() {
                ($run)(contract::save_of_a_stale_copy_is_stale(|| async { $new_adapter }));
            }

            /// D26: en cada ronda, tareas que cargaron la misma versión
            /// guardan a la vez, en hilos reales soltados por una barrera.
            #[test]
            $(#[$attribute])*
            fn concurrent_saves_of_a_version_keep_one() {
                let adapter = ($run)(async { $new_adapter });
                for round in 0..contract::ROUNDS {
                    let loaded = ($run)(contract::load_for_a_save_race(&adapter, round));
                    let barrier = std::sync::Barrier::new(contract::SAVERS);
                    let outcomes: Vec<_> = std::thread::scope(|scope| {
                        let savers: Vec<_> = (0..contract::SAVERS)
                            .map(|_| {
                                let (adapter, barrier, loaded) = (&adapter, &barrier, &loaded);
                                scope.spawn(move || {
                                    barrier.wait();
                                    ($run)(contract::race_to_save(adapter, loaded))
                                })
                            })
                            .collect();
                        savers
                            .into_iter()
                            .map(|s| {
                                s.join()
                                    .expect("contrato: una tarea no entra en pánico")
                            })
                            .collect()
                    });
                    ($run)(contract::one_save_wins(&adapter, round, &loaded, &outcomes));
                }
            }

            /// PER-3: en cada ronda, altas concurrentes de la misma clave en
            /// hilos reales, soltadas a la vez por una barrera.
            #[test]
            $(#[$attribute])*
            fn concurrent_inserts_of_a_key_keep_one() {
                let adapter = ($run)(async { $new_adapter });
                for round in 0..contract::ROUNDS {
                    let barrier = std::sync::Barrier::new(contract::CONTENDERS);
                    let outcomes: Vec<_> = std::thread::scope(|scope| {
                        let contenders: Vec<_> = (0..contract::CONTENDERS)
                            .map(|contender| {
                                let (adapter, barrier) = (&adapter, &barrier);
                                scope.spawn(move || {
                                    barrier.wait();
                                    ($run)(contract::contend_for_a_key(adapter, round, contender))
                                })
                            })
                            .collect();
                        contenders
                            .into_iter()
                            .map(|c| {
                                c.join()
                                    .expect("contrato: un competidor no entra en pánico")
                            })
                            .collect()
                    });
                    let winner = contract::one_contender_wins(round, &outcomes);
                    ($run)(contract::the_key_belongs_to_the_winner(
                        &adapter, round, winner,
                    ));
                }
            }
        }
    };
}
