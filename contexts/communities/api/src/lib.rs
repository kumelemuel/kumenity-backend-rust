//! Adaptador driving HTTP del contexto `communities` (ERR-4: el transporte se
//! traduce solo aquí).

mod api_error_http_response;
pub mod codes;
pub mod create_community;
pub mod requests;
pub mod responses;
#[cfg(test)]
mod testing;
pub mod unexpected;

use axum::{Router, routing::post};
use communities_application::ports::inbound::create_community_use_case::CreateCommunityUseCase;
use kernel::FaultReporter;
use std::sync::Arc;

/// Lo que este adaptador necesita: contratos (`UseCase`) y el `FaultReporter`
/// del árbol B, nunca implementaciones (HEX-4). Los construye el composition
/// root.
#[derive(Clone)]
pub struct CommunitiesApi {
    pub create_community: Arc<dyn CreateCommunityUseCase>,
    pub faults: Arc<dyn FaultReporter>,
}

impl CommunitiesApi {
    /// Rutas que requieren identidad (`AuthenticatedAccount`). El composition
    /// root les aplica el middleware de autenticación.
    pub fn protected(self) -> Router {
        Router::new()
            .route("/communities/create", post(create_community::create))
            .with_state(self)
    }
}
