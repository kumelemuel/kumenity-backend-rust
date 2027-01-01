/// Leaf (ERR-2): the account was already verified, so there is nothing left
/// to confirm (D21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlreadyVerified;
