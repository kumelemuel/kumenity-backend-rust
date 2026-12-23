//! Borde HTTP compartido por los adaptadores driving de todos los contextos.
//!
//! Capa Edge: ve solo el kernel. Contiene lo transversal al transporte (Problem
//! Details, identidad autenticada, manejador del árbol B, límites de frecuencia
//! y la IP del cliente), nunca tipos de un contexto.

mod client_ip;
mod identity;
mod problem;
mod rate_limit;
#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use client_ip::{ClientIpSource, ConnectionAddress, ip_key};
pub use identity::AuthenticatedAccount;
pub use problem::{CONTENT_TYPE_PROBLEM, Problem, UnexpectedProblem, unexpected};
pub use rate_limit::{InMemoryRateLimiterAdapter, RateDecision, RateLimit, RateLimiter};
