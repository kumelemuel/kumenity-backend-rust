use crate::{
    config::{outbox_retention::OutboxRetention, rate_limit::RateLimitConfig},
    containers::{
        amenope,
        bizmoune::{self, BizmouneAdapters},
    },
};
use amenope_api::AmenopeApi;
use amenope_application::ports::outbound::village_entry_repository::VillageEntryRepository;
use bizmoune_api::BizmouneApi;
use bizmoune_infrastructure::events::outbox_account_event_dispatcher::OutboxAccountEventDispatcher;
use infrastructure_stderr::StderrFaultReporterAdapter;
use kernel::{Fault, FaultReporter};
use std::sync::Arc;

/// The apis of every context, the dispatcher of the outbox of `bizmoune`
/// (D48) and the `FaultReporter` of tree B, built by the composition root
/// (HEX-2): the only place that knows implementations.
#[derive(Clone)]
pub struct AppContainer {
    pub bizmoune: BizmouneApi,
    pub bizmoune_events: Arc<OutboxAccountEventDispatcher>,
    pub amenope: AmenopeApi,
    pub faults: Arc<dyn FaultReporter>,
}

impl AppContainer {
    pub async fn build(
        bizmoune_adapters: BizmouneAdapters,
        village_entry_repository: Arc<dyn VillageEntryRepository>,
        rate_limits: RateLimitConfig,
        outbox_retention: OutboxRetention,
    ) -> Result<Self, Fault> {
        Self::compose(
            bizmoune_adapters,
            village_entry_repository,
            Arc::new(StderrFaultReporterAdapter),
            rate_limits,
            outbox_retention,
        )
        .await
    }

    /// The path of `build` with the adapters of `bizmoune` and the reporter given:
    /// a test hands in doubles here.
    #[cfg(test)]
    pub(crate) async fn assemble(
        bizmoune_adapters: BizmouneAdapters,
        faults: Arc<dyn FaultReporter>,
    ) -> Result<Self, Fault> {
        Self::compose(
            bizmoune_adapters,
            amenope::in_memory(),
            faults,
            RateLimitConfig::default(),
            OutboxRetention::default(),
        )
        .await
    }

    async fn compose(
        bizmoune_adapters: BizmouneAdapters,
        village_entry_repository: Arc<dyn VillageEntryRepository>,
        faults: Arc<dyn FaultReporter>,
        rate_limits: RateLimitConfig,
        outbox_retention: OutboxRetention,
    ) -> Result<Self, Fault> {
        let bizmoune = bizmoune::wire(
            bizmoune_adapters,
            faults.clone(),
            rate_limits,
            outbox_retention,
        )
        .await?;
        let amenope = amenope::api(village_entry_repository, faults.clone());

        Ok(Self {
            bizmoune: bizmoune.api,
            bizmoune_events: bizmoune.events,
            amenope,
            faults,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bizmoune_application::testing::FixedPasswordHashingAdapter;

    /// Never called: the start does not report the `Fault`, it returns it.
    struct StubFaultReporterAdapter;

    impl FaultReporter for StubFaultReporterAdapter {
        fn report(&self, _fault: &Fault) {}
    }

    /// TDD-1.8: without the decoy hash, sign-in would reveal which usernames
    /// exist (D6), so the `Fault` of the hasher stops the start.
    #[tokio::test]
    async fn startup_fails_when_the_decoy_hash_fails() {
        let adapters = BizmouneAdapters {
            password_hasher: Arc::new(FixedPasswordHashingAdapter::failing()),
            ..BizmouneAdapters::doubles()
        };

        let started = AppContainer::assemble(adapters, Arc::new(StubFaultReporterAdapter)).await;

        let fault = started.err().expect("the server does not start");
        assert_eq!(fault.detail().to_string(), "fixed password hashing outage");
    }
}
