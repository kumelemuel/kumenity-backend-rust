/// Field of the input that the domain refused (ERR-2). Closed: the edge gives
/// each one its code with a `match` that names every field, with no wildcard
/// (ERR-4), so a new field does not compile until it has its own.
///
/// A field refused for several reasons, each with its own code, carries the
/// reason in its variant: `Owner(OwnerRejection)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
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
