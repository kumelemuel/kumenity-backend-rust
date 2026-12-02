use communities_api::CommunitiesApi;
use communities_application::{
    commands::create_community::CreateCommunityHandler,
    ports::inbound::create_community_use_case::CreateCommunityUseCase,
};
use communities_infrastructure::in_memory::in_memory_community::InMemoryCommunityAdapter;
use infrastructure_uuid::UuidIdGeneratorAdapter;
use std::sync::Arc;

#[derive(Clone)]
pub struct CommunitiesContainer {
    pub create_community: Arc<dyn CreateCommunityUseCase + Send + Sync>,
}

impl CommunitiesContainer {
    pub fn initialize() -> Self {
        let community_repository = Arc::new(InMemoryCommunityAdapter::new());

        let create_community = CreateCommunityHandler::new(
            community_repository.clone(),
            Arc::new(UuidIdGeneratorAdapter),
        );

        Self {
            create_community: Arc::new(create_community),
        }
    }

    pub fn api(&self) -> CommunitiesApi {
        CommunitiesApi {
            create_community: self.create_community.clone(),
        }
    }
}
