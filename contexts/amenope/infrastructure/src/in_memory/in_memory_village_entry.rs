use amenope_application::ports::outbound::{
    dtos::village_entry_payloads::{VillageEntryInsertion, VillageEntrySave},
    village_entry_repository::VillageEntryRepository,
};
use amenope_domain::model::village_entry::{VillageEntry, village_id::VillageId};
use kernel::{BoxFuture, Fault};
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
};

/// Adaptador en memoria de `VillageEntryRepository`.
///
/// Casi igual a `FakeVillageEntryAdapter` mientras no haya persistencia real. No
/// se fusionan: este es un adaptador de infraestructura (de producción); aquel,
/// un doble de application (TDD-2).
#[derive(Default)]
pub struct InMemoryVillageEntryAdapter {
    entries: Mutex<HashMap<VillageId, VillageEntry>>,
}

impl InMemoryVillageEntryAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<VillageId, VillageEntry>> {
        self.entries
            .lock()
            .expect("invariante: mutex sin envenenar")
    }
}

impl VillageEntryRepository for InMemoryVillageEntryAdapter {
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a str,
    ) -> BoxFuture<'a, Result<Option<VillageEntry>, Fault>> {
        Box::pin(async move {
            Ok(self
                .store()
                .values()
                .find(|village_entry| village_entry.slug().as_str() == slug)
                .cloned())
        })
    }

    fn insert<'a>(
        &'a self,
        village_entry: &'a VillageEntry,
    ) -> BoxFuture<'a, Result<VillageEntryInsertion, Fault>> {
        Box::pin(async move {
            // Comparar y guardar bajo el mismo bloqueo: atómico (PER-3).
            let mut entries = self.store();
            if entries.contains_key(village_entry.id()) {
                return Err(Fault::new("in-memory repository: id repetido"));
            }
            if entries.values().any(|c| c.slug() == village_entry.slug()) {
                return Ok(VillageEntryInsertion::SlugTaken);
            }
            entries.insert(village_entry.id().clone(), village_entry.clone());
            Ok(VillageEntryInsertion::Inserted)
        })
    }

    fn save<'a>(
        &'a self,
        village_entry: &'a VillageEntry,
    ) -> BoxFuture<'a, Result<VillageEntrySave, Fault>> {
        Box::pin(async move {
            // Comparar la versión y guardar bajo el mismo bloqueo: atómico (D26).
            let mut entries = self.store();
            // Solo actualiza (contrato): un id desconocido es `Fault`.
            let Some(stored) = entries.get_mut(village_entry.id()) else {
                return Err(Fault::new(
                    "in-memory repository: save de un id desconocido",
                ));
            };
            // El slug es inmutable (contrato).
            if stored.slug() != village_entry.slug() {
                return Err(Fault::new("in-memory repository: save cambia el slug"));
            }
            if stored.version() != village_entry.version() {
                return Ok(VillageEntrySave::Stale);
            }
            *stored = VillageEntry::restore(
                village_entry.id().clone(),
                village_entry.registrant_id().clone(),
                village_entry.slug().clone(),
                village_entry.name().clone(),
                village_entry.is_public(),
                village_entry.version() + 1,
            );
            Ok(VillageEntrySave::Saved)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use amenope_application::{testing::block_on, village_entry_repository_contract};

    village_entry_repository_contract! {
        new_adapter: InMemoryVillageEntryAdapter::new(),
        run: block_on,
    }
}
