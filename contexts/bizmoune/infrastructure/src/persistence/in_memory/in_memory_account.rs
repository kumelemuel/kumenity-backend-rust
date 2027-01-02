use bizmoune_application::ports::outbound::{
    account_outbox_repository::AccountOutboxRepository,
    account_repository::AccountRepository,
    dtos::{
        account_outbox_payloads::{AccountOutboxClaim, AccountOutboxEntry},
        account_payloads::{AccountInsertion, AccountSave},
    },
};
use bizmoune_domain::{
    events::AccountEvent,
    model::account::{Account, account_id::AccountId, username::Username},
};
use kernel::{BoxFuture, Fault};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard},
    time::SystemTime,
};

/// Adaptador en memoria de `AccountRepository`. Sus cuentas y los eventos
/// pendientes de su outbox (`InMemoryAccountOutboxAdapter`, D48) viven bajo
/// el mismo bloqueo, así que una cuenta y sus eventos se guardan juntos o no
/// se guarda ninguno.
///
/// Casi igual a `FakeAccountAdapter` mientras no haya persistencia real. No se
/// fusionan: este es un adaptador de infraestructura (de producción); aquel,
/// un doble de application (TDD-2).
#[derive(Default)]
pub struct InMemoryAccountAdapter {
    store: Arc<Mutex<Store>>,
}

/// Adaptador en memoria de `AccountOutboxRepository` (D48): el outbox de un
/// `InMemoryAccountAdapter` (`outbox()`), sobre su mismo almacén.
pub struct InMemoryAccountOutboxAdapter {
    store: Arc<Mutex<Store>>,
}

#[derive(Default)]
struct Store {
    accounts: HashMap<AccountId, Account>,
    outbox: Vec<OutboxRecord>,
    /// El número del último evento escrito: no se repite aunque la purga
    /// borre.
    last_outbox_id: u64,
}

/// Un evento del outbox.
struct OutboxRecord {
    id: u64,
    state: OutboxState,
    attempts: u32,
    /// Su turno; `None`, ya.
    due: Option<SystemTime>,
}

/// En qué está un evento del outbox. Lo que sale de la memoria siempre se
/// lee: aquí no hay eventos ilegibles.
enum OutboxState {
    Pending(AccountEvent),
    /// Procesado en ese instante; lo secreto ya se borró (D48).
    Processed(SystemTime),
    /// Apartado; lo secreto ya se borró. La causa se descarta: un proceso en
    /// memoria no la conserva para nadie.
    SetAside,
}

impl Store {
    /// Escribe en el outbox los eventos pendientes de `account` (D48).
    fn record_events(&mut self, account: &Account) {
        for event in account.pending_events() {
            self.last_outbox_id += 1;
            self.outbox.push(OutboxRecord {
                id: self.last_outbox_id,
                state: OutboxState::Pending(event.clone()),
                attempts: 0,
                due: None,
            });
        }
    }

    fn record(&mut self, id: u64) -> Result<&mut OutboxRecord, Fault> {
        self.outbox
            .iter_mut()
            .find(|record| record.id == id)
            .ok_or_else(|| Fault::new("in-memory repository: id de outbox desconocido"))
    }

    /// El evento `id` pendiente, para cambiarlo; `None` si ya se procesó o
    /// se apartó (contrato: queda como está).
    fn pending(&mut self, id: u64) -> Result<Option<&mut OutboxRecord>, Fault> {
        let record = self.record(id)?;
        Ok(matches!(record.state, OutboxState::Pending(_)).then_some(record))
    }
}

/// `account` como lo guarda el almacén: con `version` y sin eventos
/// pendientes, que van al outbox.
fn stored(account: &Account, version: u64) -> Account {
    Account::restore(
        account.id().clone(),
        account.username().clone(),
        account.email().clone(),
        account.password().clone(),
        *account.status(),
        version,
    )
}

impl InMemoryAccountAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// El outbox de estas cuentas, sobre el mismo almacén.
    pub fn outbox(&self) -> InMemoryAccountOutboxAdapter {
        InMemoryAccountOutboxAdapter {
            store: self.store.clone(),
        }
    }

    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().expect("invariante: mutex sin envenenar")
    }
}

impl InMemoryAccountOutboxAdapter {
    fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().expect("invariante: mutex sin envenenar")
    }
}

impl AccountRepository for InMemoryAccountAdapter {
    fn find_by_username<'a>(
        &'a self,
        username: &'a Username,
    ) -> BoxFuture<'a, Result<Option<Account>, Fault>> {
        Box::pin(async move {
            Ok(self
                .store()
                .accounts
                .values()
                .find(|account| account.username().key() == username.key())
                .cloned())
        })
    }

    fn find_by_email<'a>(
        &'a self,
        email: &'a str,
    ) -> BoxFuture<'a, Result<Option<Account>, Fault>> {
        Box::pin(async move {
            Ok(self
                .store()
                .accounts
                .values()
                .find(|account| account.email().value() == email)
                .cloned())
        })
    }

    fn insert<'a>(
        &'a self,
        account: &'a Account,
    ) -> BoxFuture<'a, Result<AccountInsertion, Fault>> {
        Box::pin(async move {
            // Comparar y guardar bajo el mismo bloqueo: atómico (PER-3), con
            // los eventos de la cuenta (D48).
            let mut store = self.store();
            if store.accounts.contains_key(account.id()) {
                return Err(Fault::new("in-memory repository: id repetido"));
            }
            if store
                .accounts
                .values()
                .any(|a| a.email() == account.email())
            {
                return Ok(AccountInsertion::EmailTaken);
            }
            if store
                .accounts
                .values()
                .any(|a| a.username().key() == account.username().key())
            {
                return Ok(AccountInsertion::UsernameTaken);
            }
            store
                .accounts
                .insert(account.id().clone(), stored(account, account.version()));
            store.record_events(account);
            Ok(AccountInsertion::Inserted)
        })
    }

    fn save<'a>(&'a self, account: &'a Account) -> BoxFuture<'a, Result<AccountSave, Fault>> {
        Box::pin(async move {
            // Comparar la versión y guardar bajo el mismo bloqueo: atómico
            // (D26), con los eventos de la cuenta (D48).
            let mut store = self.store();
            // Solo actualiza (contrato): un id desconocido es `Fault`.
            let Some(existing) = store.accounts.get_mut(account.id()) else {
                return Err(Fault::new(
                    "in-memory repository: save de un id desconocido",
                ));
            };
            // El email y el username son inmutables (contrato).
            if existing.email() != account.email() || existing.username() != account.username() {
                return Err(Fault::new(
                    "in-memory repository: save cambia una clave única",
                ));
            }
            if existing.version() != account.version() {
                return Ok(AccountSave::Stale);
            }
            *existing = stored(account, account.version() + 1);
            store.record_events(account);
            Ok(AccountSave::Saved)
        })
    }
}

impl AccountOutboxRepository for InMemoryAccountOutboxAdapter {
    fn claim_due<'a>(
        &'a self,
        now: SystemTime,
        lease_until: SystemTime,
        limit: usize,
    ) -> BoxFuture<'a, Result<AccountOutboxClaim, Fault>> {
        Box::pin(async move {
            // Tomar y correr el turno bajo el mismo bloqueo: atómico.
            let mut store = self.store();
            let mut claim = AccountOutboxClaim::default();
            for record in store.outbox.iter_mut() {
                if claim.len() == limit {
                    break;
                }
                let OutboxState::Pending(event) = &record.state else {
                    continue;
                };
                if record.due.is_some_and(|due| due > now) {
                    continue;
                }
                claim.entries.push(AccountOutboxEntry {
                    id: record.id,
                    event: event.clone(),
                    attempts: record.attempts,
                });
                record.due = Some(lease_until);
            }
            Ok(claim)
        })
    }

    fn mark_processed<'a>(&'a self, id: u64, at: SystemTime) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            if let Some(record) = self.store().pending(id)? {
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
            if let Some(record) = self.store().pending(id)? {
                record.attempts = attempts;
                record.due = Some(retry_at);
            }
            Ok(())
        })
    }

    fn set_aside<'a>(
        &'a self,
        id: u64,
        _cause: &'a str,
        _at: SystemTime,
    ) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            if let Some(record) = self.store().pending(id)? {
                record.state = OutboxState::SetAside;
            }
            Ok(())
        })
    }

    fn purge_processed<'a>(&'a self, before: SystemTime) -> BoxFuture<'a, Result<u64, Fault>> {
        Box::pin(async move {
            let mut store = self.store();
            let kept = store.outbox.len();
            store.outbox.retain(
                |record| !matches!(record.state, OutboxState::Processed(at) if at < before),
            );
            Ok(u64::try_from(kept - store.outbox.len()).expect("invariante: cabe en u64"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bizmoune_application::{
        account_outbox_repository_contract, account_repository_contract, testing::block_on,
    };

    account_repository_contract! {
        new_adapter: InMemoryAccountAdapter::new(),
        run: block_on,
    }

    account_outbox_repository_contract! {
        new_adapters: {
            let accounts = InMemoryAccountAdapter::new();
            let outbox = accounts.outbox();
            (accounts, outbox)
        },
        run: block_on,
    }
}
