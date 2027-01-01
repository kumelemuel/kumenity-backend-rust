use super::super::super::errors::{
    already_verified::AlreadyVerified, code_expired::CodeExpired, not_found::NotFound,
    validation::Validation, wrong_verification_code::WrongVerificationCode,
};

/// Closed error contract (ERR-2): only the leaves this use case produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VerifyAccountError {
    NotFound(NotFound<VerifyAccountResource>),
    Validation(Validation<VerifyAccountField>),
    WrongVerificationCode(WrongVerificationCode),
    CodeExpired(CodeExpired),
    AlreadyVerified(AlreadyVerified),
}

/// Field of the input that verify refuses (ERR-2, D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyAccountField {
    Code,
}

/// What verify requires and may not find (ERR-2, D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifyAccountResource {
    Account,
}

impl From<NotFound<VerifyAccountResource>> for VerifyAccountError {
    fn from(leaf: NotFound<VerifyAccountResource>) -> Self {
        Self::NotFound(leaf)
    }
}

impl From<Validation<VerifyAccountField>> for VerifyAccountError {
    fn from(leaf: Validation<VerifyAccountField>) -> Self {
        Self::Validation(leaf)
    }
}

impl From<WrongVerificationCode> for VerifyAccountError {
    fn from(leaf: WrongVerificationCode) -> Self {
        Self::WrongVerificationCode(leaf)
    }
}

impl From<AlreadyVerified> for VerifyAccountError {
    fn from(leaf: AlreadyVerified) -> Self {
        Self::AlreadyVerified(leaf)
    }
}

impl From<CodeExpired> for VerifyAccountError {
    fn from(leaf: CodeExpired) -> Self {
        Self::CodeExpired(leaf)
    }
}
