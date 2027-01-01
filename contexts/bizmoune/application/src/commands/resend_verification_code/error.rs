use super::super::super::errors::{already_verified::AlreadyVerified, not_found::NotFound};

/// Closed error contract (ERR-2): only the leaves this use case produces. A
/// failed delivery is not one of them: it is a `Fault` (see the handler).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResendVerificationCodeError {
    NotFound(NotFound<ResendVerificationCodeResource>),
    AlreadyVerified(AlreadyVerified),
}

/// What resend requires and may not find (ERR-2, D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResendVerificationCodeResource {
    Account,
}

impl From<NotFound<ResendVerificationCodeResource>> for ResendVerificationCodeError {
    fn from(leaf: NotFound<ResendVerificationCodeResource>) -> Self {
        Self::NotFound(leaf)
    }
}

impl From<AlreadyVerified> for ResendVerificationCodeError {
    fn from(leaf: AlreadyVerified) -> Self {
        Self::AlreadyVerified(leaf)
    }
}
