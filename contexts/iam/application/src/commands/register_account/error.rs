use super::super::super::errors::{conflict::Conflict, validation::Validation};

/// Closed error contract (ERR-2): only the leaves this use case produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterAccountError {
    Validation(Validation<RegisterAccountField>),
    Conflict(Conflict<RegisterAccountResource>),
}

/// Field of the input that register refuses (ERR-2, D18). Closed and only
/// what this use case emits: the edge `fold` names every field, with no
/// wildcard (ERR-4).
///
/// The password carries its reason even with a single one: the edge must not
/// assume that every password rejection means "too short" (ERR-4.13, R11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterAccountField {
    Username,
    Email,
    Password(PasswordRejection),
}

/// Why the password policy refused the password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordRejection {
    TooShort,
}

/// What is already taken when register collides (ERR-2, D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterAccountResource {
    Email,
    Username,
}

impl From<Validation<RegisterAccountField>> for RegisterAccountError {
    fn from(leaf: Validation<RegisterAccountField>) -> Self {
        Self::Validation(leaf)
    }
}

impl From<Conflict<RegisterAccountResource>> for RegisterAccountError {
    fn from(leaf: Conflict<RegisterAccountResource>) -> Self {
        Self::Conflict(leaf)
    }
}
