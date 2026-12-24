//! The rate limits of the routes of `iam` (D30, D31), applied here, before
//! the use case: a request over a limit never reaches it.

use super::{
    authenticate_account::AuthenticateAccountLimits, codes,
    identify_account::IdentifyAccountLimits, register_account::RegisterAccountLimits,
    resend_verification_code::ResendVerificationCodeLimits, verify_account::VerifyAccountLimits,
};
use axum::{
    http::HeaderMap,
    response::{IntoResponse, Response},
};
use edge_http::{
    ClientIpSource, ConnectionAddress, Problem, RateDecision, RateLimit, RateLimiter, ip_key,
    unexpected,
};
use kernel::{Fault, FaultReporter};
use std::{sync::Arc, time::Duration};

/// The limits of every route that has them (D31). The composition root
/// reads them from the environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IamRateLimits {
    pub identify: IdentifyAccountLimits,
    pub register: RegisterAccountLimits,
    pub authenticate: AuthenticateAccountLimits,
    pub verify: VerifyAccountLimits,
    pub resend: ResendVerificationCodeLimits,
}

/// What a limited route shares with the others: the counters (one set per
/// instance) and where the client's IP comes from.
#[derive(Clone)]
pub struct RateLimiting {
    pub rate_limiter: Arc<dyn RateLimiter>,
    pub client_ip: ClientIpSource,
}

impl RateLimiting {
    /// Counts the request against its limit by IP and then against `others`,
    /// in order, and stops at the first one it is over. `None` lets the
    /// request through. An attempt that passes one limit and hits the next
    /// one still counts in the first.
    ///
    /// Without the connection address there is no IP: a wiring error (the
    /// server without `ConnectInfo`), answered through `unexpected` like a
    /// limiter that fails, and never a request without its limit.
    pub(crate) async fn refuse(
        &self,
        route: &'static str,
        request: (&HeaderMap, ConnectionAddress),
        per_ip: RateLimit,
        others: Vec<(String, RateLimit)>,
        faults: &dyn FaultReporter,
    ) -> Option<Response> {
        let (headers, connection) = request;
        let Some(ip) = self.client_ip.resolve(headers, connection) else {
            return Some(fault(
                &Fault::new(format!(
                    "{route}: sin la dirección de la conexión, no hay IP que limitar"
                )),
                faults,
            ));
        };
        let limits =
            std::iter::once((format!("iam:{route}:ip:{}", ip_key(ip)), per_ip)).chain(others);
        for (key, limit) in limits {
            match self.rate_limiter.attempt(&key, limit).await {
                Ok(RateDecision::Allowed) => {}
                Ok(RateDecision::Limited { retry_after }) => {
                    return Some(rate_limited(retry_after));
                }
                Err(error) => return Some(fault(&error, faults)),
            }
        }
        None
    }
}

/// The 500 of a `Fault` (D14), reported.
pub(crate) fn fault(error: &Fault, faults: &dyn FaultReporter) -> Response {
    unexpected(error, faults)
        .with_code(codes::INTERNAL_ERROR)
        .into_response()
}

/// D31: 429 with `Retry-After`.
fn rate_limited(retry_after: Duration) -> Response {
    Problem::too_many_requests(codes::IAM_RATE_LIMITED_MESSAGE, retry_after)
        .with_code(codes::IAM_RATE_LIMITED)
        .into_response()
}
