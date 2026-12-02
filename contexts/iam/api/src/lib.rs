//! Adaptador driving HTTP del contexto `iam` (ERR-4: el transporte se traduce
//! solo aquí).

mod api_error_http_response;
mod authenticate;
pub mod authenticate_account;
pub mod codes;
pub mod identify_account;
pub mod register_account;
pub mod requests;
pub mod responses;
#[cfg(test)]
mod testing;
pub mod unexpected;
pub mod verify_account;

use axum::{Router, middleware::from_fn_with_state, routing::post};
use iam_application::ports::inbound::{
    authenticate_account_use_case::AuthenticateAccountUseCase,
    identify_account_use_case::IdentifyAccountUseCase,
    register_account_use_case::RegisterAccountUseCase,
    verify_access_token_use_case::VerifyAccessTokenUseCase,
    verify_account_use_case::VerifyAccountUseCase,
};
use std::sync::Arc;

/// Lo que este adaptador necesita: contratos (`UseCase`), nunca
/// implementaciones (HEX-4). El `FaultReporter` de la plantilla llega con R30,
/// cuando el `fold` use `edge_http::unexpected`.
#[derive(Clone)]
pub struct IamApi {
    pub register_account: Arc<dyn RegisterAccountUseCase>,
    pub authenticate_account: Arc<dyn AuthenticateAccountUseCase>,
    pub verify_account: Arc<dyn VerifyAccountUseCase>,
    pub identify_account: Arc<dyn IdentifyAccountUseCase>,
    pub verify_access_token: Arc<dyn VerifyAccessTokenUseCase>,
}

impl IamApi {
    /// Rutas sin identidad: alta, login, verificación e identificación.
    pub fn public(&self) -> Router {
        Router::new()
            .route(
                "/auth/register",
                post(register_account::register).with_state(self.register_account.clone()),
            )
            .route(
                "/auth/authenticate",
                post(authenticate_account::authenticate)
                    .with_state(self.authenticate_account.clone()),
            )
            .route(
                "/auth/verify",
                post(verify_account::verify).with_state(self.verify_account.clone()),
            )
            .route(
                "/auth/identify",
                post(identify_account::identify).with_state(self.identify_account.clone()),
            )
    }
    /// Protege las rutas de cualquier contexto: exige `Authorization: Bearer
    /// <token>`, lo verifica y entrega la cuenta como
    /// `edge_http::AuthenticatedAccount`. Sin token válido, responde 401 sin
    /// llegar a la ruta. También envuelve el fallback de `routes`: una ruta
    /// desconocida sin token responde 401.
    ///
    /// El composition root la aplica: `iam.protect(communities.protected())`.
    /// Así ningún otro contexto depende de `iam` (HEX-1).
    pub fn protect(self, routes: Router) -> Router {
        routes.layer(from_fn_with_state(self, authenticate::handle))
    }
}
