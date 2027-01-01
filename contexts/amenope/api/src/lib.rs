//! Adaptador driving HTTP del contexto `amenope` (ERR-4: el transporte se
//! traduce solo aquí).

pub mod codes;
pub mod register_village;
pub mod requests;
pub mod responses;
#[cfg(test)]
mod testing;

use amenope_application::ports::inbound::register_village_use_case::RegisterVillageUseCase;
use axum::{Router, routing::post};
use kernel::FaultReporter;
use std::sync::Arc;

/// Lo que este adaptador necesita: contratos (`UseCase`) y el `FaultReporter`
/// del árbol B, nunca implementaciones (HEX-4). Los construye el composition
/// root.
#[derive(Clone)]
pub struct AmenopeApi {
    pub register_village: Arc<dyn RegisterVillageUseCase>,
    pub faults: Arc<dyn FaultReporter>,
}

impl AmenopeApi {
    /// Rutas que requieren identidad (`AuthenticatedAccount`). El composition
    /// root les aplica el middleware de autenticación.
    pub fn protected(self) -> Router {
        Router::new()
            .route("/communities/create", post(register_village::register))
            .with_state(self)
    }
}
