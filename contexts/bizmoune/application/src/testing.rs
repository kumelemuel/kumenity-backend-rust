//! Dobles de los puertos salientes y baterías de contrato (TDD-2): código de
//! primera clase.
//!
//! Los dobles se nombran como adaptadores (HEX-5) con un prefijo de la lista
//! cerrada de TDD-2: `Fake` si tienen estado, `Fixed` o `Stub` si responden
//! fijo, `Spy` si registran llamadas. Disponibles para los tests de este crate
//! y, con la feature `testing`, para los de otros crates.

use super::ports::outbound::{
    access_token_service::AccessTokenService,
    account_outbox_repository::AccountOutboxRepository,
    account_repository::AccountRepository,
    dtos::{
        access_token_payloads::{AccessTokenVerdict, VerificationKey},
        account_outbox_payloads::{
            AccountOutboxClaim, AccountOutboxEntry, UnreadableAccountOutboxEntry,
        },
        account_payloads::{AccountInsertion, AccountSave},
    },
    password_hashing_service::PasswordHashingService,
    verification_code_delivery_gateway::VerificationCodeDeliveryGateway,
    verification_code_hashing_service::VerificationCodeHashingService,
    verification_code_sealing_service::VerificationCodeSealingService,
    verification_code_service::VerificationCodeService,
};
use bizmoune_domain::{
    events::AccountEvent,
    model::account::{
        Account, account_id::AccountId, code_digest::CodeDigest, code_validation::CodeValidation,
        email::Email, hashed_password::HashedPassword, sealed_code::SealedCode, username::Username,
    },
};
use kernel::{BoxFuture, Clock, Fault, FaultReporter, IdGenerator};
use std::{
    collections::{HashMap, VecDeque},
    future::Future,
    pin::pin,
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicU64, Ordering},
    },
    task::{Context, Poll, Waker},
    time::{Duration, SystemTime},
};

pub mod contracts;

/// Ejecuta un future sin runtime externo.
///
/// Pensado para fakes que resuelven de inmediato; no sirve para IO real.
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(output) = future.as_mut().poll(&mut context) {
            return output;
        }
        std::thread::yield_now();
    }
}

/// Operación de `AccountRepository`, para hacer fallar solo esa en un
/// `FakeAccountAdapter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountOperation {
    FindByUsername,
    FindByEmail,
    Insert,
    Save,
    ClaimDue,
    MarkProcessed,
    ScheduleRetry,
    SetAside,
    PurgeProcessed,
}

/// Doble de `AccountRepository`: guarda en memoria, o falla.
///
/// `failing()` hace fallar todas las operaciones, como el template. Para que
/// un handler llegue a una llamada posterior a la primera y falle esa,
/// `failing_on(op)`: las demás operaciones siguen el contrato (buscan por el
/// valor pedido, `save` guarda).
///
/// Para que `save` responda `Stale` (D26), `stale_saves(n)` y
/// `overtaken_on_save_by(cuenta)`: simulan otro `save` que gana entre la
/// lectura y la escritura.
///
/// Casi igual a `InMemoryAccountAdapter` mientras no haya persistencia real.
/// No se fusionan: este es un doble de application; aquel, un adaptador de
/// infraestructura (TDD-2).
pub struct FakeAccountAdapter {
    /// Las cuentas y su outbox, bajo el mismo bloqueo, compartido con
    /// `FakeAccountOutboxAdapter`: la cuenta y sus eventos se guardan juntos
    /// o no se guarda ninguno (D48).
    store: Arc<Mutex<FakeStore>>,
    failing: Vec<AccountOperation>,
    /// `stale_reads()`: `find_by_*` no ven lo guardado.
    stale_reads: bool,
    /// Los `save` que van a perder, en orden, con lo que escribe el rival.
    rivals: Mutex<VecDeque<Rival>>,
}

#[derive(Default)]
struct FakeStore {
    accounts: Vec<Account>,
    outbox: Vec<OutboxRecord>,
    /// El número del último evento escrito: no se repite aunque la purga
    /// borre.
    last_outbox_id: u64,
    /// `failing_claims(n)`: cuántos `claim_due` más responden `Fault`.
    failing_claims: usize,
}

impl FakeStore {
    /// Escribe en el outbox los eventos pendientes de `account` (D48).
    fn record_events(&mut self, account: &Account) {
        for event in account.pending_events() {
            self.push(OutboxState::Pending(event.clone()));
        }
    }

    fn push(&mut self, state: OutboxState) {
        self.last_outbox_id += 1;
        self.outbox.push(OutboxRecord {
            id: self.last_outbox_id,
            state,
            attempts: 0,
            due: None,
        });
    }

    fn record(&mut self, id: u64) -> Result<&mut OutboxRecord, Fault> {
        self.outbox
            .iter_mut()
            .find(|record| record.id == id)
            .ok_or_else(|| Fault::new("fake repository: id de outbox desconocido"))
    }
}

/// Un evento del outbox del doble, como lo guardaría un adaptador real.
struct OutboxRecord {
    id: u64,
    state: OutboxState,
    attempts: u32,
    /// Su turno; `None`, ya.
    due: Option<SystemTime>,
}

/// En qué está un evento del outbox del doble.
enum OutboxState {
    Pending(AccountEvent),
    /// Pendiente, pero el almacén ya no lo reconstituye: la causa, sin el
    /// dato (`with_unreadable_event`).
    Unreadable(String),
    /// Procesado en ese instante; lo secreto ya se borró (D48).
    Processed(SystemTime),
    /// Apartado en `at`, con su causa; lo secreto ya se borró.
    SetAside {
        cause: String,
        at: SystemTime,
    },
}

impl OutboxState {
    fn is_pending(&self) -> bool {
        matches!(self, Self::Pending(_) | Self::Unreadable(_))
    }
}

/// Otro `save` que gana antes que el siguiente de este doble.
enum Rival {
    /// Guarda la misma cuenta: solo sube la versión.
    SameAccount,
    /// Guarda esta cuenta en lugar de la guardada.
    Writes(Account),
}

impl FakeAccountAdapter {
    pub fn empty() -> Self {
        Self::containing([])
    }

    /// Con estas cuentas ya guardadas.
    pub fn containing(accounts: impl IntoIterator<Item = Account>) -> Self {
        Self {
            store: Arc::new(Mutex::new(FakeStore {
                accounts: accounts.into_iter().collect(),
                ..FakeStore::default()
            })),
            failing: Vec::new(),
            stale_reads: false,
            rivals: Mutex::new(VecDeque::new()),
        }
    }

    /// Simula una falla técnica no declarada (árbol B) en todas las
    /// operaciones.
    pub fn failing() -> Self {
        Self {
            failing: vec![
                AccountOperation::FindByUsername,
                AccountOperation::FindByEmail,
                AccountOperation::Insert,
                AccountOperation::Save,
                AccountOperation::ClaimDue,
                AccountOperation::MarkProcessed,
                AccountOperation::ScheduleRetry,
                AccountOperation::SetAside,
                AccountOperation::PurgeProcessed,
            ],
            ..Self::empty()
        }
    }

    /// Además, `operation` responde un `Fault` (árbol B).
    pub fn failing_on(mut self, operation: AccountOperation) -> Self {
        self.failing.push(operation);
        self
    }

    /// `find_by_email` y `find_by_username` responden `None` aunque la
    /// cuenta esté guardada: simula otra alta que gana la clave entre la
    /// lectura y la escritura (PER-3). `insert` sigue el contrato.
    pub fn stale_reads(mut self) -> Self {
        self.stale_reads = true;
        self
    }

    /// Los próximos `times` `save` de una cuenta guardada responden `Stale`
    /// sin guardar nada: antes de cada uno, otro `save` gana y sube la
    /// versión guardada (D26). Los siguientes siguen el contrato.
    pub fn stale_saves(self, times: usize) -> Self {
        self.rivals
            .lock()
            .expect("invariante: mutex sin envenenar")
            .extend(std::iter::repeat_with(|| Rival::SameAccount).take(times));
        self
    }

    /// El próximo `save` de la cuenta con el id de `rival` responde `Stale`:
    /// antes, otro `save` gana y deja guardada `rival`, con la versión
    /// guardada más 1 (D26). Encolado después de los de `stale_saves`.
    pub fn overtaken_on_save_by(self, rival: Account) -> Self {
        self.rivals
            .lock()
            .expect("invariante: mutex sin envenenar")
            .push_back(Rival::Writes(rival));
        self
    }

    /// Lo guardado, en orden de alta.
    pub fn saved(&self) -> Vec<Account> {
        self.lock().accounts.clone()
    }

    /// Los eventos pendientes del outbox que se leen, en orden de escritura
    /// (D48).
    pub fn outbox(&self) -> Vec<AccountEvent> {
        self.lock()
            .outbox
            .iter()
            .filter_map(|record| match &record.state {
                OutboxState::Pending(event) => Some(event.clone()),
                _ => None,
            })
            .collect()
    }

    /// Los eventos apartados del outbox, con su causa y cuándo se
    /// apartaron, en orden de escritura.
    pub fn set_aside_events(&self) -> Vec<(u64, String, SystemTime)> {
        self.lock()
            .outbox
            .iter()
            .filter_map(|record| match &record.state {
                OutboxState::SetAside { cause, at } => Some((record.id, cause.clone(), *at)),
                _ => None,
            })
            .collect()
    }

    /// Cuántos eventos procesados quedan en el outbox (los que la purga no
    /// borró todavía).
    pub fn processed_events(&self) -> usize {
        self.lock()
            .outbox
            .iter()
            .filter(|record| matches!(record.state, OutboxState::Processed(_)))
            .count()
    }

    /// Además, un evento pendiente que el almacén ya no reconstituye (un dato
    /// corrupto), escrito ahora: `claim_due` lo devuelve en `unreadable`, con
    /// `cause`.
    pub fn with_unreadable_event(self, cause: &str) -> Self {
        self.lock().push(OutboxState::Unreadable(cause.to_string()));
        self
    }

    /// Desde ahora, los próximos `times` `claim_due` responden `Fault` (una
    /// base caída); los siguientes siguen el contrato.
    pub fn fail_next_claims(&self, times: usize) {
        self.lock().failing_claims = times;
    }

    /// El outbox de estas cuentas, sobre el mismo almacén, con las mismas
    /// fallas (`failing_on`).
    pub fn outbox_adapter(&self) -> FakeAccountOutboxAdapter {
        FakeAccountOutboxAdapter {
            store: self.store.clone(),
            failing: self.failing.clone(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, FakeStore> {
        self.store.lock().expect("invariante: mutex sin envenenar")
    }

    fn store(&self, operation: AccountOperation) -> Result<MutexGuard<'_, FakeStore>, Fault> {
        if self.failing.contains(&operation) {
            return Err(Fault::new("fake repository outage"));
        }
        Ok(self.lock())
    }
}

/// `account`, como si se hubiera guardado con `version`.
fn at_version(account: &Account, version: u64) -> Account {
    Account::restore(
        account.id().clone(),
        account.username().clone(),
        account.email().clone(),
        account.password().clone(),
        *account.status(),
        version,
    )
}

impl AccountRepository for FakeAccountAdapter {
    fn find_by_username<'a>(
        &'a self,
        username: &'a Username,
    ) -> BoxFuture<'a, Result<Option<Account>, Fault>> {
        Box::pin(async move {
            let store = self.store(AccountOperation::FindByUsername)?;
            Ok(store
                .accounts
                .iter()
                .find(|account| account.username().key() == username.key())
                .filter(|_| !self.stale_reads)
                .cloned())
        })
    }

    fn find_by_email<'a>(
        &'a self,
        email: &'a str,
    ) -> BoxFuture<'a, Result<Option<Account>, Fault>> {
        Box::pin(async move {
            let store = self.store(AccountOperation::FindByEmail)?;
            Ok(store
                .accounts
                .iter()
                .find(|account| account.email().value() == email)
                .filter(|_| !self.stale_reads)
                .cloned())
        })
    }

    fn insert<'a>(
        &'a self,
        account: &'a Account,
    ) -> BoxFuture<'a, Result<AccountInsertion, Fault>> {
        Box::pin(async move {
            // Comparar y guardar bajo el mismo bloqueo: atómico (PER-3).
            let mut store = self.store(AccountOperation::Insert)?;
            if store.accounts.iter().any(|a| a.id() == account.id()) {
                return Err(Fault::new("fake repository: id repetido"));
            }
            if store.accounts.iter().any(|a| a.email() == account.email()) {
                return Ok(AccountInsertion::EmailTaken);
            }
            if store
                .accounts
                .iter()
                .any(|a| a.username().key() == account.username().key())
            {
                return Ok(AccountInsertion::UsernameTaken);
            }
            // Sin sus eventos, que van al outbox (D48).
            store.accounts.push(at_version(account, account.version()));
            store.record_events(account);
            Ok(AccountInsertion::Inserted)
        })
    }

    fn save<'a>(&'a self, account: &'a Account) -> BoxFuture<'a, Result<AccountSave, Fault>> {
        Box::pin(async move {
            // Comparar la versión y guardar bajo el mismo bloqueo: atómico (D26).
            let mut store = self.store(AccountOperation::Save)?;
            // Solo actualiza (contrato): un id desconocido es `Fault`.
            let Some(existing) = store.accounts.iter_mut().find(|a| a.id() == account.id()) else {
                return Err(Fault::new("fake repository: save de un id desconocido"));
            };
            {
                // El rival de la cabeza, si es de esta cuenta: `SameAccount`
                // lo es de cualquiera; `Writes`, solo de la de su id.
                let mut rivals = self.rivals.lock().expect("invariante: mutex sin envenenar");
                let applies = match rivals.front() {
                    Some(Rival::SameAccount) => true,
                    Some(Rival::Writes(other)) => other.id() == existing.id(),
                    None => false,
                };
                let rival = if applies { rivals.pop_front() } else { None };
                drop(rivals);
                if let Some(rival) = rival {
                    let written = match rival {
                        Rival::SameAccount => existing.clone(),
                        Rival::Writes(other) => other,
                    };
                    *existing = at_version(&written, existing.version() + 1);
                    return Ok(AccountSave::Stale);
                }
            }
            // El email y el username son inmutables (contrato).
            if existing.email() != account.email() || existing.username() != account.username() {
                return Err(Fault::new("fake repository: save cambia una clave única"));
            }
            if existing.version() != account.version() {
                return Ok(AccountSave::Stale);
            }
            *existing = at_version(account, account.version() + 1);
            store.record_events(account);
            Ok(AccountSave::Saved)
        })
    }
}

/// Doble de `AccountOutboxRepository` (D48): el outbox de un
/// `FakeAccountAdapter` (`outbox_adapter()`), sobre su mismo almacén.
pub struct FakeAccountOutboxAdapter {
    store: Arc<Mutex<FakeStore>>,
    failing: Vec<AccountOperation>,
}

impl FakeAccountOutboxAdapter {
    /// Simula una falla técnica no declarada (árbol B) en todas las
    /// operaciones, sobre un almacén vacío.
    pub fn failing() -> Self {
        FakeAccountAdapter::failing().outbox_adapter()
    }

    fn store(&self, operation: AccountOperation) -> Result<MutexGuard<'_, FakeStore>, Fault> {
        if self.failing.contains(&operation) {
            return Err(Fault::new("fake repository outage"));
        }
        Ok(self.store.lock().expect("invariante: mutex sin envenenar"))
    }
}

impl AccountOutboxRepository for FakeAccountOutboxAdapter {
    fn claim_due<'a>(
        &'a self,
        now: SystemTime,
        lease_until: SystemTime,
        limit: usize,
    ) -> BoxFuture<'a, Result<AccountOutboxClaim, Fault>> {
        Box::pin(async move {
            // Tomar y correr el turno bajo el mismo bloqueo: atómico.
            let mut store = self.store(AccountOperation::ClaimDue)?;
            if store.failing_claims > 0 {
                store.failing_claims -= 1;
                return Err(Fault::new("fake repository outage"));
            }
            let mut claim = AccountOutboxClaim::default();
            for record in store.outbox.iter_mut() {
                if claim.len() == limit {
                    break;
                }
                if record.due.is_some_and(|due| due > now) {
                    continue;
                }
                match &record.state {
                    OutboxState::Pending(event) => claim.entries.push(AccountOutboxEntry {
                        id: record.id,
                        event: event.clone(),
                        attempts: record.attempts,
                    }),
                    OutboxState::Unreadable(cause) => {
                        claim.unreadable.push(UnreadableAccountOutboxEntry {
                            id: record.id,
                            cause: cause.clone(),
                        })
                    }
                    OutboxState::Processed(_) | OutboxState::SetAside { .. } => continue,
                }
                record.due = Some(lease_until);
            }
            Ok(claim)
        })
    }

    fn mark_processed<'a>(&'a self, id: u64, at: SystemTime) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            let mut store = self.store(AccountOperation::MarkProcessed)?;
            let record = store.record(id)?;
            // Uno ya procesado o apartado queda como está (contrato).
            if record.state.is_pending() {
                record.state = OutboxState::Processed(at);
            }
            Ok(())
        })
    }

    fn schedule_retry<'a>(
        &'a self,
        id: u64,
        attempts: u32,
        retry_at: SystemTime,
    ) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            let mut store = self.store(AccountOperation::ScheduleRetry)?;
            let record = store.record(id)?;
            // Uno ya procesado o apartado queda como está (contrato).
            if record.state.is_pending() {
                record.attempts = attempts;
                record.due = Some(retry_at);
            }
            Ok(())
        })
    }

    fn set_aside<'a>(
        &'a self,
        id: u64,
        cause: &'a str,
        at: SystemTime,
    ) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            let mut store = self.store(AccountOperation::SetAside)?;
            let record = store.record(id)?;
            // Uno ya procesado o apartado queda como está (contrato).
            if record.state.is_pending() {
                record.state = OutboxState::SetAside {
                    cause: cause.to_string(),
                    at,
                };
            }
            Ok(())
        })
    }

    fn purge_processed<'a>(&'a self, before: SystemTime) -> BoxFuture<'a, Result<u64, Fault>> {
        Box::pin(async move {
            let mut store = self.store(AccountOperation::PurgeProcessed)?;
            let kept = store.outbox.len();
            store.outbox.retain(
                |record| !matches!(record.state, OutboxState::Processed(at) if at < before),
            );
            Ok(u64::try_from(kept - store.outbox.len()).expect("invariante: cabe en u64"))
        })
    }
}

/// Operación de `PasswordHashingService`, para hacer fallar solo esa en un
/// `FixedPasswordHashingAdapter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordHashingOperation {
    Hash,
    Verify,
}

/// Marca de los hashes del doble. Larga para que el hash sea un
/// `HashedPassword` válido (contrato).
const FIXED_HASH_PREFIX: &str = "$fixed-password-hashing-adapter$v=1$not-a-real-hash$";

/// Doble de `PasswordHashingService`, determinista y coherente (TDD-2.4): el
/// hash se deriva de la contraseña y `verify` solo acepta la contraseña con
/// la que se generó. Un hash que no produjo es un `Fault`, como un hash
/// corrupto en el adaptador real.
///
/// No es criptográfico: el hash contiene la contraseña. Solo para tests.
///
/// Fallas como en `FakeAccountAdapter`: `failing()` hace fallar todo;
/// `failing_on(op)`, solo esa operación.
#[derive(Default)]
pub struct FixedPasswordHashingAdapter {
    failing: Vec<PasswordHashingOperation>,
}

impl FixedPasswordHashingAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Simula una falla técnica no declarada (árbol B) en todas las
    /// operaciones.
    pub fn failing() -> Self {
        Self {
            failing: vec![
                PasswordHashingOperation::Hash,
                PasswordHashingOperation::Verify,
            ],
        }
    }

    /// Además, `operation` responde un `Fault` (árbol B).
    pub fn failing_on(mut self, operation: PasswordHashingOperation) -> Self {
        self.failing.push(operation);
        self
    }

    fn check(&self, operation: PasswordHashingOperation) -> Result<(), Fault> {
        if self.failing.contains(&operation) {
            return Err(Fault::new("fixed password hashing outage"));
        }
        Ok(())
    }
}

impl PasswordHashingService for FixedPasswordHashingAdapter {
    fn hash<'a>(&'a self, password: &'a str) -> BoxFuture<'a, Result<HashedPassword, Fault>> {
        Box::pin(async move {
            self.check(PasswordHashingOperation::Hash)?;
            Ok(
                HashedPassword::new(format!("{FIXED_HASH_PREFIX}{password}")).expect(
                    "invariante: el prefijo ya es más largo que lo que pide HashedPassword",
                ),
            )
        })
    }

    fn verify<'a>(
        &'a self,
        password: &'a str,
        hashed_password: &'a HashedPassword,
    ) -> BoxFuture<'a, Result<bool, Fault>> {
        Box::pin(async move {
            self.check(PasswordHashingOperation::Verify)?;
            let hashed = hashed_password
                .value()
                .strip_prefix(FIXED_HASH_PREFIX)
                .ok_or_else(|| Fault::new("fixed password hashing: unreadable hash"))?;
            Ok(hashed == password)
        })
    }
}

/// Doble de `PasswordHashingService` que registra cada `verify` y responde
/// como `FixedPasswordHashingAdapter`, así que pasa la misma batería.
///
/// Fallas como en el Fixed interno, en el que delega: `failing()` hace fallar
/// todo; `failing_on(op)`, solo esa operación. Un `verify` que falla también
/// queda registrado.
#[derive(Default)]
pub struct SpyPasswordHashingAdapter {
    hasher: FixedPasswordHashingAdapter,
    verify_calls: Mutex<Vec<(String, String)>>,
}

impl SpyPasswordHashingAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Simula una falla técnica no declarada (árbol B) en todas las
    /// operaciones, como `FixedPasswordHashingAdapter::failing()`.
    pub fn failing() -> Self {
        Self {
            hasher: FixedPasswordHashingAdapter::failing(),
            ..Self::default()
        }
    }

    /// Además, `operation` responde un `Fault` (árbol B).
    pub fn failing_on(self, operation: PasswordHashingOperation) -> Self {
        Self {
            hasher: self.hasher.failing_on(operation),
            ..self
        }
    }

    /// `(contraseña, hash)` de cada `verify`, en orden.
    pub fn verify_calls(&self) -> Vec<(String, String)> {
        self.verify_calls
            .lock()
            .expect("invariante: mutex sin envenenar")
            .clone()
    }
}

impl PasswordHashingService for SpyPasswordHashingAdapter {
    fn hash<'a>(&'a self, password: &'a str) -> BoxFuture<'a, Result<HashedPassword, Fault>> {
        Box::pin(async move { self.hasher.hash(password).await })
    }

    fn verify<'a>(
        &'a self,
        password: &'a str,
        hashed_password: &'a HashedPassword,
    ) -> BoxFuture<'a, Result<bool, Fault>> {
        Box::pin(async move {
            self.verify_calls
                .lock()
                .expect("invariante: mutex sin envenenar")
                .push((password.to_string(), hashed_password.value().clone()));
            self.hasher.verify(password, hashed_password).await
        })
    }
}

/// Operación de `AccessTokenService`, para hacer fallar solo esa en un
/// `FakeAccessTokenAdapter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessTokenOperation {
    Issue,
    Verify,
    VerificationKeys,
}

/// Un token emitido por `FakeAccessTokenAdapter`.
struct IssuedToken {
    account_id: String,
    expired: bool,
}

/// Doble de `AccessTokenService`: solo valen los tokens vigentes que emitió
/// esta instancia. Cada token es único entre todas las instancias, así que
/// otra instancia hace de emisor con otra clave: no acepta los tokens de esta,
/// ni los confunde con los suyos.
///
/// Fallas como en `FakeAccountAdapter`: `failing()` hace fallar todo;
/// `failing_on(op)`, solo esa operación.
#[derive(Default)]
pub struct FakeAccessTokenAdapter {
    issued: Mutex<HashMap<String, IssuedToken>>,
    failing: Vec<AccessTokenOperation>,
}

impl FakeAccessTokenAdapter {
    /// The `kid` of the two keys `verification_keys` answers, in order:
    /// the one that signs and one that only verifies, as after a rotation.
    pub const KIDS: [&str; 2] = ["fake-active-key", "fake-previous-key"];
    /// Their modulus (`n`), opaque: the double does not sign with it.
    pub const MODULUS: &str = "ZmFrZS1tb2R1bHVz";
    /// Their public exponent (`e`): 65537.
    pub const EXPONENT: &str = "AQAB";

    pub fn new() -> Self {
        Self::default()
    }

    /// Simula una falla técnica no declarada (árbol B) en todas las
    /// operaciones.
    pub fn failing() -> Self {
        Self {
            failing: vec![
                AccessTokenOperation::Issue,
                AccessTokenOperation::Verify,
                AccessTokenOperation::VerificationKeys,
            ],
            ..Self::default()
        }
    }

    /// Además, `operation` responde un `Fault` (árbol B).
    pub fn failing_on(mut self, operation: AccessTokenOperation) -> Self {
        self.failing.push(operation);
        self
    }

    /// Emite un token ya vencido para `account_id`, con la clave de esta
    /// instancia.
    pub fn issue_expired(&self, account_id: &str) -> String {
        self.record(account_id, true)
    }

    fn record(&self, account_id: &str, expired: bool) -> String {
        static NEXT_TOKEN: AtomicU64 = AtomicU64::new(0);
        let token = format!(
            "fake-access-token.{}",
            NEXT_TOKEN.fetch_add(1, Ordering::Relaxed)
        );
        let mut issued = self.issued.lock().expect("invariante: mutex sin envenenar");
        issued.insert(
            token.clone(),
            IssuedToken {
                account_id: account_id.to_string(),
                expired,
            },
        );
        token
    }

    fn check(&self, operation: AccessTokenOperation) -> Result<(), Fault> {
        if self.failing.contains(&operation) {
            return Err(Fault::new("fake access token outage"));
        }
        Ok(())
    }
}

impl AccessTokenService for FakeAccessTokenAdapter {
    fn issue<'a>(&'a self, account_id: &'a str) -> BoxFuture<'a, Result<String, Fault>> {
        Box::pin(async move {
            self.check(AccessTokenOperation::Issue)?;
            Ok(self.record(account_id, false))
        })
    }

    fn verify<'a>(&'a self, token: &'a str) -> BoxFuture<'a, Result<AccessTokenVerdict, Fault>> {
        Box::pin(async move {
            self.check(AccessTokenOperation::Verify)?;
            let issued = self.issued.lock().expect("invariante: mutex sin envenenar");
            Ok(match issued.get(token) {
                Some(IssuedToken {
                    account_id,
                    expired: false,
                }) => AccessTokenVerdict::Valid {
                    account_id: account_id.clone(),
                },
                _ => AccessTokenVerdict::Invalid,
            })
        })
    }

    fn verification_keys(&self) -> BoxFuture<'_, Result<Vec<VerificationKey>, Fault>> {
        Box::pin(async move {
            self.check(AccessTokenOperation::VerificationKeys)?;
            Ok(Self::KIDS
                .iter()
                .map(|kid| VerificationKey {
                    kid: kid.to_string(),
                    alg: "RS256".to_string(),
                    modulus: Self::MODULUS.to_string(),
                    exponent: Self::EXPONENT.to_string(),
                })
                .collect())
        })
    }
}

/// Doble de `VerificationCodeService`: responde siempre el mismo código, o
/// falla. Una sola operación, así que no tiene `failing_on`.
pub struct FixedVerificationCodeAdapter {
    code: CodeValidation,
    failing: bool,
}

impl FixedVerificationCodeAdapter {
    pub fn new(code: u32) -> Self {
        Self {
            code: CodeValidation::new(code).expect("invariante: código de prueba de seis dígitos"),
            failing: false,
        }
    }

    /// Simula una falla técnica no declarada (árbol B).
    pub fn failing() -> Self {
        Self {
            failing: true,
            ..Self::new(123_123)
        }
    }
}

impl VerificationCodeService for FixedVerificationCodeAdapter {
    fn generate(&self) -> BoxFuture<'_, Result<CodeValidation, Fault>> {
        Box::pin(async move {
            if self.failing {
                return Err(Fault::new("fixed verification code outage"));
            }
            Ok(self.code)
        })
    }
}

/// Doble de `VerificationCodeService` con estado: responde los códigos de
/// `sequence` en orden y vuelve a empezar al terminar, o falla. Sirve cuando
/// un flujo pide más de un código (el alta y un reenvío) y tienen que ser
/// distintos. Una sola operación, así que no tiene `failing_on`.
pub struct FakeVerificationCodeAdapter {
    codes: Vec<CodeValidation>,
    next: Mutex<usize>,
    failing: bool,
}

impl FakeVerificationCodeAdapter {
    pub fn sequence(codes: impl IntoIterator<Item = u32>) -> Self {
        let codes: Vec<CodeValidation> = codes
            .into_iter()
            .map(|code| {
                CodeValidation::new(code).expect("invariante: código de prueba de seis dígitos")
            })
            .collect();
        assert!(!codes.is_empty(), "invariante: la secuencia tiene códigos");
        Self {
            codes,
            next: Mutex::new(0),
            failing: false,
        }
    }

    /// Simula una falla técnica no declarada (árbol B).
    pub fn failing() -> Self {
        Self {
            failing: true,
            ..Self::sequence([123_123])
        }
    }
}

impl VerificationCodeService for FakeVerificationCodeAdapter {
    fn generate(&self) -> BoxFuture<'_, Result<CodeValidation, Fault>> {
        Box::pin(async move {
            if self.failing {
                return Err(Fault::new("fake verification code outage"));
            }
            let mut next = self.next.lock().expect("invariante: mutex sin envenenar");
            let code = self.codes[*next % self.codes.len()];
            *next += 1;
            Ok(code)
        })
    }
}

/// Doble de `VerificationCodeHashingService` (TDD-2: `Spy`, registra las
/// cuentas de cada llamada), determinista y coherente (TDD-2.4): el digest de un código son sus cuatro bytes en big-endian y
/// ceros, el mismo que `AccountFactory::digest_of` de `bizmoune_domain` (un test lo
/// comprueba), así que una cuenta de prueba pendiente de un código se
/// confirma con ese código. Una sola operación, así que no tiene
/// `failing_on`.
///
/// El digest no depende de la cuenta (las cuentas de prueba del dominio no
/// saben su id cuando se arma su código): registra para qué cuenta se pidió
/// cada uno (`hashed_for`), y los tests de los handlers comprueban que es la
/// del caso. Que la cuenta cambie el digest lo prueba el adaptador HMAC.
///
/// No es criptográfico: el digest contiene el código. Solo para tests.
#[derive(Default)]
pub struct SpyVerificationCodeHashingAdapter {
    failing: bool,
    hashed_for: Mutex<Vec<AccountId>>,
}

impl SpyVerificationCodeHashingAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Simula una falla técnica no declarada (árbol B).
    pub fn failing() -> Self {
        Self {
            failing: true,
            ..Self::default()
        }
    }

    /// El digest que responde para `code`, sin pasar por el puerto.
    pub fn digest_of(code: u32) -> CodeDigest {
        let mut bytes = [0; CodeDigest::LEN];
        bytes[..4].copy_from_slice(&code.to_be_bytes());
        CodeDigest::new(bytes)
    }

    /// Las cuentas de cada `hash`, en orden, también de los que fallaron.
    pub fn hashed_for(&self) -> Vec<AccountId> {
        self.hashed_for
            .lock()
            .expect("invariante: mutex sin envenenar")
            .clone()
    }
}

impl VerificationCodeHashingService for SpyVerificationCodeHashingAdapter {
    fn hash<'a>(
        &'a self,
        account: &'a AccountId,
        code: &'a CodeValidation,
    ) -> BoxFuture<'a, Result<CodeDigest, Fault>> {
        Box::pin(async move {
            self.hashed_for
                .lock()
                .expect("invariante: mutex sin envenenar")
                .push(account.clone());
            if self.failing {
                return Err(Fault::new("fixed verification code hashing outage"));
            }
            Ok(Self::digest_of(*code.value()))
        })
    }
}

/// Doble de `VerificationCodeSealingService` (D48), determinista y coherente
/// (TDD-2.4): sella `fake-sealed:` y el código XOR una máscara, en hex, como
/// `AccountFactory::sealed_of` del dominio (un test lo comprueba), y abre solo
/// lo que tiene esa forma. Lo demás es un `Fault`, como un sellado de otra clave en el
/// adaptador real. No ata el código a la cuenta: eso lo prueba el adaptador
/// AES-GCM.
///
/// No es criptográfico: la máscara es fija. Solo para tests.
#[derive(Default)]
pub struct FixedVerificationCodeSealingAdapter {
    failing: bool,
}

impl FixedVerificationCodeSealingAdapter {
    const MASK: u32 = 0xa5a5_a5a5;

    /// Lo que sella para `code`, sin pasar por el puerto.
    pub fn sealed_of(code: u32) -> SealedCode {
        SealedCode::new(format!("fake-sealed:{:08x}", code ^ Self::MASK).into_bytes())
    }

    pub fn new() -> Self {
        Self::default()
    }

    /// Simula una falla técnica no declarada (árbol B) en las dos
    /// operaciones.
    pub fn failing() -> Self {
        Self { failing: true }
    }
}

impl VerificationCodeSealingService for FixedVerificationCodeSealingAdapter {
    fn seal<'a>(
        &'a self,
        _account: &'a AccountId,
        code: &'a CodeValidation,
    ) -> BoxFuture<'a, Result<SealedCode, Fault>> {
        Box::pin(async move {
            if self.failing {
                return Err(Fault::new("fake verification code sealing outage"));
            }
            Ok(Self::sealed_of(*code.value()))
        })
    }

    fn open<'a>(
        &'a self,
        _account: &'a AccountId,
        sealed: &'a SealedCode,
    ) -> BoxFuture<'a, Result<CodeValidation, Fault>> {
        Box::pin(async move {
            if self.failing {
                return Err(Fault::new("fake verification code sealing outage"));
            }
            std::str::from_utf8(sealed.as_bytes())
                .ok()
                .and_then(|text| text.strip_prefix("fake-sealed:"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .and_then(|masked| CodeValidation::new(masked ^ Self::MASK).ok())
                .ok_or_else(|| Fault::new("fake verification code sealing: not sealed here"))
        })
    }
}

/// Doble del `Clock` del kernel: un reloj que solo avanza cuando el test lo
/// dice (TDD-2: `Fake`, con estado). Compartido con `Arc`, el test lo avanza
/// mientras la app lo usa (los tests HTTP del vencimiento, D24).
pub struct FakeClockAdapter(Mutex<SystemTime>);

impl FakeClockAdapter {
    /// Parado en `now`.
    pub fn at(now: SystemTime) -> Self {
        Self(Mutex::new(now))
    }

    pub fn advance(&self, by: Duration) {
        *self.0.lock().expect("invariante: mutex sin envenenar") += by;
    }
}

impl Clock for FakeClockAdapter {
    fn now(&self) -> SystemTime {
        *self.0.lock().expect("invariante: mutex sin envenenar")
    }
}

/// Doble de `VerificationCodeDeliveryGateway`: registra cada entrega
/// (email y código), o falla. Una sola operación, así que no tiene
/// `failing_on`: `failing()` la hace fallar (como
/// `FixedVerificationCodeAdapter`). Una entrega que falla también queda
/// registrada: se intentó.
#[derive(Default)]
pub struct SpyVerificationCodeDeliveryAdapter {
    failing: std::sync::atomic::AtomicBool,
    deliveries: Mutex<Vec<(String, u32)>>,
}

impl SpyVerificationCodeDeliveryAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Simula una falla técnica no declarada (árbol B).
    pub fn failing() -> Self {
        let spy = Self::default();
        spy.set_failing(true);
        spy
    }

    /// Apaga o vuelve a encender la entrega mientras la app la usa: el
    /// servidor de correo se cae y vuelve (D48).
    pub fn set_failing(&self, failing: bool) {
        self.failing
            .store(failing, std::sync::atomic::Ordering::SeqCst);
    }

    /// `(email, código)` de cada entrega intentada, en orden.
    pub fn deliveries(&self) -> Vec<(String, u32)> {
        self.deliveries
            .lock()
            .expect("invariante: mutex sin envenenar")
            .clone()
    }
}

impl VerificationCodeDeliveryGateway for SpyVerificationCodeDeliveryAdapter {
    fn deliver<'a>(
        &'a self,
        email: &'a Email,
        code: &'a CodeValidation,
    ) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            self.deliveries
                .lock()
                .expect("invariante: mutex sin envenenar")
                .push((email.value().clone(), *code.value()));
            if self.failing.load(std::sync::atomic::Ordering::SeqCst) {
                return Err(Fault::new("spy verification code delivery outage"));
            }
            Ok(())
        })
    }
}

/// Doble del `FaultReporter` del kernel: registra el detalle de cada `Fault`
/// reportado.
#[derive(Default)]
pub struct SpyFaultReporterAdapter {
    reported: Mutex<Vec<String>>,
}

impl SpyFaultReporterAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// El detalle (`Fault::detail`) de cada `Fault` reportado, en orden.
    pub fn reported(&self) -> Vec<String> {
        self.reported
            .lock()
            .expect("invariante: mutex sin envenenar")
            .clone()
    }
}

impl FaultReporter for SpyFaultReporterAdapter {
    fn report(&self, fault: &Fault) {
        self.reported
            .lock()
            .expect("invariante: mutex sin envenenar")
            .push(fault.detail().to_string());
    }
}

/// Answers always the same id (TDD-2: `Fixed`, fixed answer).
pub struct FixedIdGeneratorAdapter(pub &'static str);

impl IdGenerator for FixedIdGeneratorAdapter {
    fn next_id(&self) -> String {
        self.0.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    mod fake_account {
        use super::*;

        crate::account_repository_contract! {
            new_adapter: FakeAccountAdapter::empty(),
            run: block_on,
        }

        crate::account_outbox_repository_contract! {
            new_adapters: {
                let accounts = FakeAccountAdapter::empty();
                let outbox = accounts.outbox_adapter();
                (accounts, outbox)
            },
            run: block_on,
        }

        use bizmoune_domain::model::account::account_factory::AccountFactory;

        /// Un evento ilegible vuelve aparte, cuenta en el `limit` y su turno
        /// corre como el de cualquier otro (contrato de `claim_due`). En
        /// memoria no hay ilegibles, así que esto lo prueban el doble y
        /// Postgres (`outbox_corrupt_data.rs`), no la batería.
        #[test]
        fn an_unreadable_event_counts_in_the_limit_and_keeps_its_lease() {
            let at = |seconds| SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(seconds);
            let accounts = FakeAccountAdapter::empty().with_unreadable_event("dato corrupto");
            let ana = Account::create(
                AccountId::new("id-ana".into()),
                AccountFactory::draft("ana".into(), "ana@example.com".into(), "password123")
                    .expect("a valid draft"),
                HashedPassword::new(FIXED_HASH_PREFIX.to_string() + "ana").expect("a valid hash"),
                CodeDigest::new([1; CodeDigest::LEN]),
                SealedCode::new(vec![1; 34]),
                at(0),
            );
            block_on(accounts.insert(&ana)).expect("inserts");
            let outbox = accounts.outbox_adapter();

            let first = block_on(outbox.claim_due(at(1), at(61), 1)).expect("claims");
            let during = block_on(outbox.claim_due(at(60), at(120), 10)).expect("claims");
            let after = block_on(outbox.claim_due(at(61), at(121), 10)).expect("claims");

            assert_eq!(
                first.unreadable,
                [UnreadableAccountOutboxEntry {
                    id: 1,
                    cause: "dato corrupto".into()
                }]
            );
            assert!(first.entries.is_empty());
            assert_eq!((during.unreadable.len(), during.entries.len()), (0, 1));
            assert_eq!((after.unreadable.len(), after.entries.len()), (1, 0));
        }

        /// D26: the rival only overtakes the save of its own account; a save
        /// of another one follows the contract and leaves the rival queued.
        #[test]
        fn overtaken_on_save_by_only_affects_the_rival_account() {
            let ana = AccountFactory::dummy_account();
            let other = AccountFactory::dummy_account_with_status(
                bizmoune_domain::model::account::account_status::AccountStatus::Active,
            );
            let adapter = FakeAccountAdapter::containing([ana.clone(), other.clone()])
                .overtaken_on_save_by(other.clone());

            assert_eq!(block_on(adapter.save(&ana)).ok(), Some(AccountSave::Saved));
            assert_eq!(
                block_on(adapter.save(&other)).ok(),
                Some(AccountSave::Stale)
            );
            let saved = adapter.saved();
            assert_eq!(saved[0].id(), ana.id());
            assert_eq!(saved[1].id(), other.id());
            assert_eq!(saved[1].version(), 1);
        }
    }

    mod fake_access_token {
        use super::*;

        crate::access_token_service_contract! {
            new_service: FakeAccessTokenAdapter::new(),
            expired_token: |service: &FakeAccessTokenAdapter, account_id: &str| {
                service.issue_expired(account_id)
            },
            another_issuer: FakeAccessTokenAdapter::new(),
            run: block_on,
        }
    }

    mod fixed_password_hashing {
        use super::*;

        crate::password_hashing_service_contract! {
            new_service: FixedPasswordHashingAdapter::new(),
            run: block_on,
        }
    }

    mod fixed_verification_code {
        use super::*;

        crate::verification_code_service_contract! {
            new_service: FixedVerificationCodeAdapter::new(123_123),
            run: block_on,
        }
    }

    mod fake_verification_code {
        use super::*;

        crate::verification_code_service_contract! {
            new_service: FakeVerificationCodeAdapter::sequence([123_123, 654_321]),
            run: block_on,
        }

        #[test]
        fn answers_the_sequence_in_order_and_starts_over() {
            let codes = FakeVerificationCodeAdapter::sequence([111_111, 222_222]);

            let drawn: Vec<u32> = (0..3)
                .map(|_| *block_on(codes.generate()).expect("sano").value())
                .collect();

            assert_eq!(drawn, vec![111_111, 222_222, 111_111]);
        }

        #[test]
        fn failing_answers_a_fault() {
            assert!(block_on(FakeVerificationCodeAdapter::failing().generate()).is_err());
        }
    }

    mod fixed_verification_code_hashing {
        use super::*;
        use bizmoune_domain::model::account::account_factory::AccountFactory;

        crate::verification_code_hashing_service_contract! {
            new_service: SpyVerificationCodeHashingAdapter::new(),
            run: block_on,
        }

        crate::verification_code_sealing_service_contract! {
            new_service: FixedVerificationCodeSealingAdapter::new(),
            run: block_on,
        }

        /// `AccountFactory::sealed_of` is what the double seals.
        #[test]
        fn the_fixed_sealing_seals_as_the_account_factory() {
            let code = CodeValidation::new(424_242).expect("a valid code");

            let sealed = block_on(
                FixedVerificationCodeSealingAdapter::new()
                    .seal(&AccountId::new("id-ana".to_string()), &code),
            );

            assert_eq!(sealed.ok(), Some(AccountFactory::sealed_of(424_242)));
            assert_eq!(
                FixedVerificationCodeSealingAdapter::sealed_of(424_242),
                AccountFactory::sealed_of(424_242)
            );
        }

        /// The accounts of `AccountFactory::pending(code)` are confirmed with
        /// `code`: both doubles compute the same digest.
        #[test]
        fn answers_the_digest_of_the_domain_test_accounts() {
            for code in [100_000, 123_123, 999_999] {
                let digest = block_on(SpyVerificationCodeHashingAdapter::new().hash(
                    &AccountId::new("id-john_doe".to_string()),
                    &CodeValidation::new(code).expect("invariante: código de prueba válido"),
                ))
                .expect("el doble sano no falla");

                assert_eq!(digest, AccountFactory::digest_of(code), "{code}");
            }
        }

        #[test]
        fn failing_answers_a_fault() {
            let code = CodeValidation::new(123_123).expect("invariante: código de prueba válido");

            let account = AccountId::new("id-john_doe".to_string());

            assert!(
                block_on(SpyVerificationCodeHashingAdapter::failing().hash(&account, &code))
                    .is_err()
            );
        }

        #[test]
        fn records_the_account_of_each_hash() {
            let hasher = SpyVerificationCodeHashingAdapter::new();
            let code = CodeValidation::new(123_123).expect("invariante: código de prueba válido");
            let ana = AccountId::new("id-ana".to_string());
            let bob = AccountId::new("id-bob".to_string());

            block_on(hasher.hash(&ana, &code)).expect("el doble sano no falla");
            block_on(hasher.hash(&bob, &code)).expect("el doble sano no falla");

            assert_eq!(hasher.hashed_for(), vec![ana, bob]);
        }
    }

    mod fake_clock {
        use super::*;

        #[test]
        fn stays_until_advanced() {
            let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
            let clock = FakeClockAdapter::at(start);

            assert_eq!(clock.now(), start);
            clock.advance(Duration::from_secs(30));
            assert_eq!(clock.now(), start + Duration::from_secs(30));
        }
    }

    mod spy_verification_code_delivery {
        use super::*;

        crate::verification_code_delivery_gateway_contract! {
            new_adapter: SpyVerificationCodeDeliveryAdapter::new(),
            run: block_on,
        }

        fn deliver(adapter: &SpyVerificationCodeDeliveryAdapter) -> Result<(), Fault> {
            block_on(adapter.deliver(
                &Email::new("ana@example.com".into()).expect("invariante: email válido"),
                &CodeValidation::new(123_456).expect("invariante: código válido"),
            ))
        }

        #[test]
        fn records_each_delivery() {
            let adapter = SpyVerificationCodeDeliveryAdapter::new();

            deliver(&adapter).expect("el Spy sano entrega");

            assert_eq!(
                adapter.deliveries(),
                [("ana@example.com".to_string(), 123_456)]
            );
        }

        #[test]
        fn failing_fails_and_still_records_the_attempt() {
            let adapter = SpyVerificationCodeDeliveryAdapter::failing();

            assert!(deliver(&adapter).is_err());
            assert_eq!(adapter.deliveries().len(), 1);
        }
    }

    mod spy_password_hashing {
        use super::*;

        crate::password_hashing_service_contract! {
            new_service: SpyPasswordHashingAdapter::new(),
            run: block_on,
        }
    }

    mod spy_password_hashing_failures {
        use super::*;

        fn hashed() -> HashedPassword {
            block_on(FixedPasswordHashingAdapter::new().hash("password"))
                .expect("invariante: el doble sano no falla")
        }

        #[test]
        fn failing_fails_every_operation() {
            let spy = SpyPasswordHashingAdapter::failing();

            assert!(block_on(spy.hash("password")).is_err());
            assert!(block_on(spy.verify("password", &hashed())).is_err());
        }

        #[test]
        fn failing_on_fails_only_that_operation() {
            let spy = SpyPasswordHashingAdapter::new().failing_on(PasswordHashingOperation::Verify);

            assert!(block_on(spy.hash("password")).is_ok());
            assert!(block_on(spy.verify("password", &hashed())).is_err());
        }

        #[test]
        fn a_failing_verify_is_still_recorded() {
            let spy = SpyPasswordHashingAdapter::failing();
            let hashed = hashed();

            let _ = block_on(spy.verify("password", &hashed));

            assert_eq!(
                spy.verify_calls(),
                vec![("password".to_string(), hashed.value().clone())]
            );
        }
    }
}
