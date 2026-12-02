use crate::{
    config::app::AppConfig,
    containers::{
        communities,
        iam::{self, IamAdapters},
    },
};
use communities_api::CommunitiesApi;
use iam_api::IamApi;
use infrastructure_stderr::StderrFaultReporterAdapter;
use shared::{Fault, FaultReporter};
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
    pub async fn build(config: &AppConfig) -> Result<Self, Fault> {
        Self::assemble(
            IamAdapters::production(&config.jwt),
            Arc::new(StderrFaultReporterAdapter),
        )
        .await
    }

    /// The path of `build` with the adapters of `iam` and the reporter given:
    /// a test hands in doubles here.
    pub(crate) async fn assemble(
        iam_adapters: IamAdapters,
        faults: Arc<dyn FaultReporter>,
    ) -> Result<Self, Fault> {
        let iam = iam::api(iam_adapters, faults.clone()).await?;
        let communities = communities::api(faults.clone());

        Ok(Self {
            iam,
            communities,
            faults,
        })
    }
}
