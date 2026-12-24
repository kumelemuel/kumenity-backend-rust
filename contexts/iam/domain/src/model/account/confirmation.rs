use super::Account;

/// What `Account::confirm` decided when the account was still pending and
/// its code still in time. Each variant carries the account to save: a failed
/// attempt is part of the state (D25), so the caller saves it before
/// answering, as it saves the confirmation.
#[derive(Debug, Clone)]
pub enum Confirmation {
    /// The right code, in time: the active account.
    Confirmed(Account),
    /// A wrong code: the account with the attempt counted, and attempts left.
    WrongCode(Account),
    /// A wrong code that was the last attempt (D25): the account with its
    /// code spent. It answers as an expired code (D29).
    Exhausted(Account),
}
