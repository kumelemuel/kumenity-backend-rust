/// Field of the input that the domain refused (ERR-2). Closed: each edge
/// `fold` names every field, with no wildcard (ERR-4), so a new field does not
/// compile until it has its code (or, in a use case that does not emit it,
/// its 500).
///
/// A field refused for several reasons, each with its own code, carries the
/// reason in its variant. The password carries it even with a single reason:
/// the edge must not assume that every password rejection means "too short"
/// (ERR-4.13, R11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Username,
    Email,
    Password(PasswordRejection),
    Code,
}

/// Why the password policy refused the password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordRejection {
    TooShort,
}
