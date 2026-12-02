use communities_application::ports::outbound::community_repository::CommunityRepository;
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

    fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            self.store()
                .insert(community.id().clone(), community.clone());
            Ok(())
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
