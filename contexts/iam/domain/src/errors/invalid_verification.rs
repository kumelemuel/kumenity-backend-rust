use std::fmt;

/// The registration cannot be confirmed with this code: it is not the one
/// delivered, or the account is no longer pending verification (D1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidVerification;

impl fmt::Display for InvalidVerification {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Verification process is invalid")
    }
}
