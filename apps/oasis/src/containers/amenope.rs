use crate::config::store::Store;
use amenope_api::AmenopeApi;
use amenope_application::{
    commands::register_village::RegisterVillageHandler,
    ports::outbound::village_entry_repository::VillageEntryRepository,
};
use amenope_infrastructure::in_memory::in_memory_village_entry::InMemoryVillageEntryAdapter;
use amenope_infrastructure_postgres::PostgresVillageEntryAdapter;
use infrastructure_uuid::UuidIdGeneratorAdapter;
use kernel::{Fault, FaultReporter};
use std::sync::Arc;

/// The repository of `amenope` for `store` (`COMMUNITIES_STORE`). A
/// `Fault` here is a startup failure: `main` reports it.
pub async fn repository(store: &Store) -> Result<Arc<dyn VillageEntryRepository>, Fault> {
    Ok(match store {
        Store::Memory => Arc::new(InMemoryVillageEntryAdapter::new()),
        Store::Postgres { url } => Arc::new(PostgresVillageEntryAdapter::connect(url).await?),
    })
}

/// The in-memory repository: the one of the HTTP tests (`build_app_with`).
pub fn in_memory() -> Arc<dyn VillageEntryRepository> {
    Arc::new(InMemoryVillageEntryAdapter::new())
}

/// Builds the use cases of `amenope` on `village_entry_repository` and hands
/// them to its api.
pub fn api(
    village_entry_repository: Arc<dyn VillageEntryRepository>,
    faults: Arc<dyn FaultReporter>,
) -> AmenopeApi {
    AmenopeApi {
        register_village: Arc::new(RegisterVillageHandler::new(
            village_entry_repository,
            Arc::new(UuidIdGeneratorAdapter),
        )),
        faults,
    }
}
