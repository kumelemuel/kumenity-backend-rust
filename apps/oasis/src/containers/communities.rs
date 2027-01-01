use crate::config::store::Store;
use communities_api::CommunitiesApi;
use communities_application::{
    commands::create_community::CreateCommunityHandler,
    ports::outbound::community_repository::CommunityRepository,
};
use communities_infrastructure::in_memory::in_memory_community::InMemoryCommunityAdapter;
use communities_infrastructure_postgres::PostgresCommunityAdapter;
use infrastructure_uuid::UuidIdGeneratorAdapter;
use kernel::{Fault, FaultReporter};
use std::sync::Arc;

/// The repository of `communities` for `store` (`COMMUNITIES_STORE`). A
/// `Fault` here is a startup failure: `main` reports it.
pub async fn repository(store: &Store) -> Result<Arc<dyn CommunityRepository>, Fault> {
    Ok(match store {
        Store::Memory => Arc::new(InMemoryCommunityAdapter::new()),
        Store::Postgres { url } => Arc::new(PostgresCommunityAdapter::connect(url).await?),
    })
}

/// The in-memory repository: the one of the HTTP tests (`build_app_with`).
pub fn in_memory() -> Arc<dyn CommunityRepository> {
    Arc::new(InMemoryCommunityAdapter::new())
}

/// Builds the use cases of `communities` on `community_repository` and hands
/// them to its api.
pub fn api(
    community_repository: Arc<dyn CommunityRepository>,
    faults: Arc<dyn FaultReporter>,
) -> CommunitiesApi {
    CommunitiesApi {
        create_community: Arc::new(CreateCommunityHandler::new(
            community_repository,
            Arc::new(UuidIdGeneratorAdapter),
        )),
        faults,
    }
}
