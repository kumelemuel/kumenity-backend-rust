//! Adaptador driving HTTP del contexto `iam` (ERR-4: el transporte se traduce
//! solo aquí).

mod authenticate;
pub mod authenticate_account;
pub mod codes;
pub mod identify_account;
pub mod register_account;
pub mod requests;
pub mod resend_verification_code;
pub mod responses;
#[cfg(test)]
mod testing;
pub mod verify_account;

use axum::{Router, middleware::from_fn_with_state, routing::post};
use edge_http::{ClientIpSource, RateLimiter};
use iam_application::ports::inbound::{
    authenticate_account_use_case::AuthenticateAccountUseCase,
    identify_account_use_case::IdentifyAccountUseCase,
    register_account_use_case::RegisterAccountUseCase,
    resend_verification_code_use_case::ResendVerificationCodeUseCase,
    verify_access_token_use_case::VerifyAccessTokenUseCase,
    verify_account_use_case::VerifyAccountUseCase,
};
use kernel::FaultReporter;
use resend_verification_code::{ResendVerificationCodeLimits, ResendVerificationCodeState};
use std::sync::Arc;

/// Lo que este adaptador necesita: contratos (`UseCase`), el `FaultReporter`
/// del árbol B y los límites de frecuencia (D31), nunca implementaciones
/// (HEX-4). Los construye el composition root.
#[derive(Clone)]
pub struct IamApi {
    pub register_account: Arc<dyn RegisterAccountUseCase>,
    pub authenticate_account: Arc<dyn AuthenticateAccountUseCase>,
    pub verify_account: Arc<dyn VerifyAccountUseCase>,
    pub identify_account: Arc<dyn IdentifyAccountUseCase>,
    pub verify_access_token: Arc<dyn VerifyAccessTokenUseCase>,
    pub resend_verification_code: Arc<dyn ResendVerificationCodeUseCase>,
    pub faults: Arc<dyn FaultReporter>,
    /// Los contadores de los límites (D31): uno por instancia, compartido
    /// por todas las rutas que limitan.
    pub rate_limiter: Arc<dyn RateLimiter>,
    pub resend_limits: ResendVerificationCodeLimits,
    /// De dónde sale la IP de los límites por IP.
    pub client_ip: ClientIpSource,
}

impl IamApi {
    /// Rutas sin identidad: alta, login, verificación, reenvío del código e
    /// identificación.
    pub fn public(&self) -> Router {
        Router::new()
            .route(
                "/auth/register",
                post(register_account::register)
                    .with_state((self.register_account.clone(), self.faults.clone())),
            )
            .route(
                "/auth/authenticate",
                post(authenticate_account::authenticate)
                    .with_state((self.authenticate_account.clone(), self.faults.clone())),
            )
            .route(
                "/auth/verify",
                post(verify_account::verify)
                    .with_state((self.verify_account.clone(), self.faults.clone())),
            )
            .route(
                "/auth/verification-code/resend",
                post(resend_verification_code::resend).with_state(ResendVerificationCodeState {
                    use_case: self.resend_verification_code.clone(),
                    faults: self.faults.clone(),
                    rate_limiter: self.rate_limiter.clone(),
                    limits: self.resend_limits,
                    client_ip: self.client_ip,
                }),
            )
            .route(
                "/auth/identify",
                post(identify_account::identify)
                    .with_state((self.identify_account.clone(), self.faults.clone())),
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
