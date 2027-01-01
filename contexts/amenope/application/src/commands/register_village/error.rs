use super::super::super::errors::{conflict::Conflict, validation::Validation};

/// Closed error contract (ERR-2): only the leaves this use case produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterVillageError {
    Validation(Validation<RegisterVillageField>),
    Conflict(Conflict<RegisterVillageResource>),
}

/// Field of the input that the registration refuses (ERR-2, D18). Closed: the edge
/// gives each one its code with a `match` that names every field, with no
/// wildcard (ERR-4), so a new field does not compile until it has its own.
///
/// A field refused for several reasons, each with its own code, carries the
/// reason in its variant: `Registrant(RegistrantRejection)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterVillageField {
    Slug,
    Name,
    Registrant(RegistrantRejection),
}

/// Why the subject of the verified identity is not a valid registrant (D2 a): the
/// nil UUID, or something that is not a canonical UUID (D17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrantRejection {
    Nil,
    WrongFormat,
}

/// What is already taken when the registration collides (ERR-2, D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterVillageResource {
    Slug,
}

impl From<Validation<RegisterVillageField>> for RegisterVillageError {
    fn from(leaf: Validation<RegisterVillageField>) -> Self {
        Self::Validation(leaf)
    }
}

impl From<Conflict<RegisterVillageResource>> for RegisterVillageError {
    fn from(leaf: Conflict<RegisterVillageResource>) -> Self {
        Self::Conflict(leaf)
    }
}
