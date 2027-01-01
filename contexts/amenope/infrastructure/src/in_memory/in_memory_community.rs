use communities_application::ports::outbound::{
    community_repository::CommunityRepository,
    dtos::community_payloads::{CommunityInsertion, CommunitySave},
};
use communities_domain::model::community::{Community, community_id::CommunityId};
use kernel::{BoxFuture, Fault};
use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard},
};

/// Adaptador en memoria de `CommunityRepository`.
///
/// Casi igual a `FakeCommunityAdapter` mientras no haya persistencia real. No
/// se fusionan: este es un adaptador de infraestructura (de producción); aquel,
/// un doble de application (TDD-2).
#[derive(Default)]
pub struct InMemoryCommunityAdapter {
    communities: Mutex<HashMap<CommunityId, Community>>,
}

impl InMemoryCommunityAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<CommunityId, Community>> {
        self.communities
            .lock()
            .expect("invariante: mutex sin envenenar")
    }
}

impl CommunityRepository for InMemoryCommunityAdapter {
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a str,
    ) -> BoxFuture<'a, Result<Option<Community>, Fault>> {
        Box::pin(async move {
            Ok(self
                .store()
                .values()
                .find(|community| community.slug().as_str() == slug)
                .cloned())
        })
    }

    fn insert<'a>(
        &'a self,
        community: &'a Community,
    ) -> BoxFuture<'a, Result<CommunityInsertion, Fault>> {
        Box::pin(async move {
            // Comparar y guardar bajo el mismo bloqueo: atómico (PER-3).
            let mut communities = self.store();
            if communities.contains_key(community.id()) {
                return Err(Fault::new("in-memory repository: id repetido"));
            }
            if communities.values().any(|c| c.slug() == community.slug()) {
                return Ok(CommunityInsertion::SlugTaken);
            }
            communities.insert(community.id().clone(), community.clone());
            Ok(CommunityInsertion::Inserted)
        })
    }

    fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<CommunitySave, Fault>> {
        Box::pin(async move {
            // Comparar la versión y guardar bajo el mismo bloqueo: atómico (D26).
            let mut communities = self.store();
            // Solo actualiza (contrato): un id desconocido es `Fault`.
            let Some(stored) = communities.get_mut(community.id()) else {
                return Err(Fault::new(
                    "in-memory repository: save de un id desconocido",
                ));
            };
            // El slug es inmutable (contrato).
            if stored.slug() != community.slug() {
                return Err(Fault::new("in-memory repository: save cambia el slug"));
            }
            if stored.version() != community.version() {
                return Ok(CommunitySave::Stale);
            }
            *stored = Community::restore(
                community.id().clone(),
                community.owner_id().clone(),
                community.slug().clone(),
                community.name().clone(),
                community.is_public(),
                community.version() + 1,
            );
            Ok(CommunitySave::Saved)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use communities_application::{community_repository_contract, testing::block_on};

    community_repository_contract! {
        new_adapter: InMemoryCommunityAdapter::new(),
        run: block_on,
    }
}
