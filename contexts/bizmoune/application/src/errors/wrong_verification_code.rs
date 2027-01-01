/// Leaf (ERR-2): the account is pending verification, but the code is not
/// the one delivered. An account already verified is `AlreadyVerified` (D21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrongVerificationCode;
