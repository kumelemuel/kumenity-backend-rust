/// Leaf (ERR-2): the account is pending verification, but its code expired
/// (D24) or ran out of attempts (D25), whatever the code submitted. The same
/// leaf for both (D29): the client asks for a new code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodeExpired;
