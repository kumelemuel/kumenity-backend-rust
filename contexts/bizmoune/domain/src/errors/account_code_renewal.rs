/// Why `Account::renew_code` refused (closed): the handler translates each
/// variant to its own leaf (ERR-2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountCodeRenewalError {
    /// The account is no longer pending verification: there is no code to
    /// renew (D21).
    AlreadyVerified,
}
