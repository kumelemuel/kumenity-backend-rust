use crate::{
    config::rate_limit::RateLimitConfig,
    containers::{
        communities,
        iam::{self, IamAdapters},
    },
};
use communities_api::CommunitiesApi;
use communities_application::ports::outbound::community_repository::CommunityRepository;
use iam_api::IamApi;
use infrastructure_stderr::StderrFaultReporterAdapter;
use kernel::{Fault, FaultReporter};
use std::sync::Arc;

/// The apis of every context and the `FaultReporter` of tree B, built by the
/// composition root (HEX-2): the only place that knows implementations.
#[derive(Clone)]
pub struct AppContainer {
    pub iam: IamApi,
    pub communities: CommunitiesApi,
    pub faults: Arc<dyn FaultReporter>,
}

impl AppContainer {
    pub async fn build(
        iam_adapters: IamAdapters,
        communities: Arc<dyn CommunityRepository>,
        rate_limits: RateLimitConfig,
    ) -> Result<Self, Fault> {
        Self::compose(
            iam_adapters,
            communities,
            Arc::new(StderrFaultReporterAdapter),
            rate_limits,
        )
        .await
    }

    /// The path of `build` with the adapters of `iam` and the reporter given:
    /// a test hands in doubles here.
    #[cfg(test)]
    pub(crate) async fn assemble(
        iam_adapters: IamAdapters,
        faults: Arc<dyn FaultReporter>,
    ) -> Result<Self, Fault> {
        Self::compose(
            iam_adapters,
            communities::in_memory(),
            faults,
            RateLimitConfig::default(),
        )
        .await
    }

    async fn compose(
        iam_adapters: IamAdapters,
        community_repository: Arc<dyn CommunityRepository>,
        faults: Arc<dyn FaultReporter>,
        rate_limits: RateLimitConfig,
    ) -> Result<Self, Fault> {
        let iam = iam::api(iam_adapters, faults.clone(), rate_limits).await?;
        let communities = communities::api(community_repository, faults.clone());

        Ok(Self {
            iam,
            communities,
            faults,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iam_application::testing::FixedPasswordHashingAdapter;

    /// Never called: the start does not report the `Fault`, it returns it.
    struct StubFaultReporterAdapter;

    impl FaultReporter for StubFaultReporterAdapter {
        fn report(&self, _fault: &Fault) {}
    }

    /// TDD-1.8: without the decoy hash, sign-in would reveal which usernames
    /// exist (D6), so the `Fault` of the hasher stops the start.
    #[tokio::test]
    async fn startup_fails_when_the_decoy_hash_fails() {
        let adapters = IamAdapters {
            password_hasher: Arc::new(FixedPasswordHashingAdapter::failing()),
            ..IamAdapters::doubles()
        };

        let started = AppContainer::assemble(adapters, Arc::new(StubFaultReporterAdapter)).await;

        let fault = started.err().expect("the server does not start");
        assert_eq!(fault.detail().to_string(), "fixed password hashing outage");
    }
}
