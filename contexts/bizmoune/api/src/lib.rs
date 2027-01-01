//! Adaptador driving HTTP del contexto `bizmoune` (ERR-4: el transporte se traduce
//! solo aquí).

mod authenticate;
pub mod authenticate_account;
pub mod codes;
pub mod identify_account;
pub mod list_verification_keys;
pub mod rate_limits;
pub mod register_account;
pub mod requests;
pub mod resend_verification_code;
pub mod responses;
#[cfg(test)]
mod testing;
pub mod verify_account;

use authenticate_account::AuthenticateAccountState;
use axum::{
    Router,
    middleware::from_fn_with_state,
    routing::{get, post},
};
use bizmoune_application::ports::inbound::{
    authenticate_account_use_case::AuthenticateAccountUseCase,
    identify_account_use_case::IdentifyAccountUseCase,
    list_verification_keys_use_case::ListVerificationKeysUseCase,
    register_account_use_case::RegisterAccountUseCase,
    resend_verification_code_use_case::ResendVerificationCodeUseCase,
    verify_access_token_use_case::VerifyAccessTokenUseCase,
    verify_account_use_case::VerifyAccountUseCase,
};
use identify_account::IdentifyAccountState;
use kernel::FaultReporter;
use list_verification_keys::ListVerificationKeysState;
use rate_limits::{BizmouneRateLimits, RateLimiting};
use register_account::RegisterAccountState;
use resend_verification_code::ResendVerificationCodeState;
use std::sync::Arc;
use verify_account::VerifyAccountState;

/// Lo que este adaptador necesita: contratos (`UseCase`), el `FaultReporter`
/// del árbol B y los límites de frecuencia (D31), nunca implementaciones
/// (HEX-4). Los construye el composition root.
#[derive(Clone)]
pub struct BizmouneApi {
    pub register_account: Arc<dyn RegisterAccountUseCase>,
    pub authenticate_account: Arc<dyn AuthenticateAccountUseCase>,
    pub verify_account: Arc<dyn VerifyAccountUseCase>,
    pub identify_account: Arc<dyn IdentifyAccountUseCase>,
    pub verify_access_token: Arc<dyn VerifyAccessTokenUseCase>,
    pub list_verification_keys: Arc<dyn ListVerificationKeysUseCase>,
    pub resend_verification_code: Arc<dyn ResendVerificationCodeUseCase>,
    pub faults: Arc<dyn FaultReporter>,
    /// Los contadores de los límites (D31), uno por instancia y compartido
    /// por todas las rutas que limitan, y de dónde sale la IP.
    pub rate_limiting: RateLimiting,
    /// Los umbrales de cada ruta (D30, D31).
    pub rate_limits: BizmouneRateLimits,
}

impl BizmouneApi {
    /// Rutas sin identidad: alta, login, verificación, reenvío del código,
    /// identificación y el JWKS (`GET /.well-known/jwks.json`).
    pub fn public(&self) -> Router {
        Router::new()
            .route(
                "/auth/register",
                post(register_account::register).with_state(RegisterAccountState {
                    use_case: self.register_account.clone(),
                    faults: self.faults.clone(),
                    rate_limiting: self.rate_limiting.clone(),
                    limits: self.rate_limits.register,
                }),
            )
            .route(
                "/auth/authenticate",
                post(authenticate_account::authenticate).with_state(AuthenticateAccountState {
                    use_case: self.authenticate_account.clone(),
                    faults: self.faults.clone(),
                    rate_limiting: self.rate_limiting.clone(),
                    limits: self.rate_limits.authenticate,
                }),
            )
            .route(
                "/auth/verify",
                post(verify_account::verify).with_state(VerifyAccountState {
                    use_case: self.verify_account.clone(),
                    faults: self.faults.clone(),
                    rate_limiting: self.rate_limiting.clone(),
                    limits: self.rate_limits.verify,
                }),
            )
            .route(
                "/auth/verification-code/resend",
                post(resend_verification_code::resend).with_state(ResendVerificationCodeState {
                    use_case: self.resend_verification_code.clone(),
                    faults: self.faults.clone(),
                    rate_limiting: self.rate_limiting.clone(),
                    limits: self.rate_limits.resend,
                }),
            )
            .route(
                "/auth/identify",
                post(identify_account::identify).with_state(IdentifyAccountState {
                    use_case: self.identify_account.clone(),
                    faults: self.faults.clone(),
                    rate_limiting: self.rate_limiting.clone(),
                    limits: self.rate_limits.identify,
                }),
            )
            .route(
                "/.well-known/jwks.json",
                get(list_verification_keys::jwks).with_state(ListVerificationKeysState {
                    use_case: self.list_verification_keys.clone(),
                    faults: self.faults.clone(),
                }),
            )
    }

    /// Protege las rutas de cualquier contexto: exige `Authorization: Bearer
    /// <token>`, lo verifica y entrega la cuenta como
    /// `edge_http::AuthenticatedAccount`. Sin token válido, responde 401 sin
    /// llegar a la ruta. También envuelve el fallback de `routes`: una ruta
    /// desconocida sin token responde 401.
    ///
    /// El composition root la aplica: `bizmoune.protect(amenope.protected())`.
    /// Así ningún otro contexto depende de `bizmoune` (HEX-1).
    pub fn protect(self, routes: Router) -> Router {
        routes.layer(from_fn_with_state(self, authenticate::handle))
    }
}
