use bizmoune_application::ports::outbound::{
    account_repository::AccountRepository,
    dtos::account_payloads::{AccountInsertion, AccountSave},
};
use bizmoune_domain::model::account::{Account, account_id::AccountId, username::Username};
use kernel::{BoxFuture, Fault};
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
};

/// Adaptador en memoria de `AccountRepository`.
///
/// Casi igual a `FakeAccountAdapter` mientras no haya persistencia real. No se
/// fusionan: este es un adaptador de infraestructura (de producción); aquel,
/// un doble de application (TDD-2).
#[derive(Default)]
pub struct InMemoryAccountAdapter {
    accounts: Mutex<HashMap<AccountId, Account>>,
}

impl InMemoryAccountAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<AccountId, Account>> {
        self.accounts
            .lock()
            .expect("invariante: mutex sin envenenar")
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
            // Comparar y guardar bajo el mismo bloqueo: atómico (PER-3).
            let mut accounts = self.store();
            if accounts.contains_key(account.id()) {
                return Err(Fault::new("in-memory repository: id repetido"));
            }
            if accounts.values().any(|a| a.email() == account.email()) {
                return Ok(AccountInsertion::EmailTaken);
            }
            if accounts
                .values()
                .any(|a| a.username().key() == account.username().key())
            {
                return Ok(AccountInsertion::UsernameTaken);
            }
            accounts.insert(account.id().clone(), account.clone());
            Ok(AccountInsertion::Inserted)
        })
    }

    fn save<'a>(&'a self, account: &'a Account) -> BoxFuture<'a, Result<AccountSave, Fault>> {
        Box::pin(async move {
            // Comparar la versión y guardar bajo el mismo bloqueo: atómico (D26).
            let mut accounts = self.store();
            // Solo actualiza (contrato): un id desconocido es `Fault`.
            let Some(stored) = accounts.get_mut(account.id()) else {
                return Err(Fault::new(
                    "in-memory repository: save de un id desconocido",
                ));
            };
            // El email y el username son inmutables (contrato).
            if stored.email() != account.email() || stored.username() != account.username() {
                return Err(Fault::new(
                    "in-memory repository: save cambia una clave única",
                ));
            }
            if stored.version() != account.version() {
                return Ok(AccountSave::Stale);
            }
            *stored = Account::restore(
                account.id().clone(),
                account.username().clone(),
                account.email().clone(),
                account.password().clone(),
                *account.status(),
                account.version() + 1,
            );
            Ok(AccountSave::Saved)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bizmoune_application::{account_repository_contract, testing::block_on};

    account_repository_contract! {
        new_adapter: InMemoryAccountAdapter::new(),
        run: block_on,
    }
}
