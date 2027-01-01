use super::super::super::errors::{
    authentication_not_allowed::AuthenticationNotAllowed, sign_in_failed::SignInFailed,
};

/// Closed error contract (ERR-2): only the leaves this use case produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthenticateAccountError {
    SignInFailed(SignInFailed),
    AuthenticationNotAllowed(AuthenticationNotAllowed),
}

impl From<SignInFailed> for AuthenticateAccountError {
    fn from(leaf: SignInFailed) -> Self {
        Self::SignInFailed(leaf)
    }
}

impl From<AuthenticationNotAllowed> for AuthenticateAccountError {
    fn from(leaf: AuthenticationNotAllowed) -> Self {
        Self::AuthenticationNotAllowed(leaf)
    }
}
