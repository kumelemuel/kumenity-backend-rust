/// Why `Account::confirm` refused without changing the account (closed): the
/// handler translates each variant to its own leaf (ERR-2, D21, D29). A wrong
/// code changes the account, so it is not here but in `Confirmation`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountConfirmationError {
    /// The code expired (D24) or its attempts ran out (D25), whatever the
    /// code submitted: there is no code to confirm until a new one (D29).
    CodeExpired,
    /// The account is no longer pending verification.
    AlreadyVerified,
}
