use communities_api::CommunitiesApi;
use communities_application::commands::create_community::CreateCommunityHandler;
use communities_infrastructure::in_memory::in_memory_community::InMemoryCommunityAdapter;
use infrastructure_uuid::UuidIdGeneratorAdapter;
use shared::FaultReporter;
use std::sync::Arc;

/// Builds the adapters and use cases of `communities` and hands them to its
/// api.
pub fn api(faults: Arc<dyn FaultReporter>) -> CommunitiesApi {
    let community_repository = Arc::new(InMemoryCommunityAdapter::new());

    CommunitiesApi {
        create_community: Arc::new(CreateCommunityHandler::new(
            community_repository,
            Arc::new(UuidIdGeneratorAdapter),
        )),
        faults,
    }
}
