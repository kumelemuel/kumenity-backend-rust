use super::super::super::errors::{conflict::Conflict, validation::Validation};

/// Closed error contract (ERR-2): only the leaves this use case produces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CreateCommunityError {
    Validation(Validation<CreateCommunityField>),
    Conflict(Conflict<CreateCommunityResource>),
}

/// Field of the input that create refuses (ERR-2, D18). Closed: the edge
/// gives each one its code with a `match` that names every field, with no
/// wildcard (ERR-4), so a new field does not compile until it has its own.
///
/// A field refused for several reasons, each with its own code, carries the
/// reason in its variant: `Owner(OwnerRejection)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateCommunityField {
    Slug,
    Name,
    Owner(OwnerRejection),
}

/// Why the subject of the verified identity is not a valid owner (D2 a): the
/// nil UUID, or something that is not a canonical UUID (D17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnerRejection {
    Nil,
    WrongFormat,
}

/// What is already taken when create collides (ERR-2, D18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateCommunityResource {
    Slug,
}

impl From<Validation<CreateCommunityField>> for CreateCommunityError {
    fn from(leaf: Validation<CreateCommunityField>) -> Self {
        Self::Validation(leaf)
    }
}

impl From<Conflict<CreateCommunityResource>> for CreateCommunityError {
    fn from(leaf: Conflict<CreateCommunityResource>) -> Self {
        Self::Conflict(leaf)
    }
}
