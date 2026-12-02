/// Why `Account::confirm` refused (closed): the handler translates each
/// variant to its own leaf (ERR-2, D21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountConfirmationError {
    /// The code is not the one delivered.
    WrongCode,
    /// The account is no longer pending verification.
    AlreadyVerified,
}
