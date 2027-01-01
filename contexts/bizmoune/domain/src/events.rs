//! Domain events of `Account` (HEX-7, D48).

use super::model::account::{
    account_id::AccountId, email::Email, pending_code::CODE_LIFETIME, sealed_code::SealedCode,
};
use kernel::DomainEvent;
use std::time::SystemTime;

/// A fact of an account that others react to. The repository keeps the
/// pending ones of an account in its outbox, in the same transaction as the
/// account (D48).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccountEvent {
    VerificationCodeIssued(VerificationCodeIssued),
}

impl DomainEvent for AccountEvent {}

/// A new verification code for `email`, at registration or on a resend
/// (D23). The code travels sealed (D48): whoever delivers it opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationCodeIssued {
    pub account_id: AccountId,
    pub email: Email,
    pub sealed_code: SealedCode,
    pub issued_at: SystemTime,
}

impl VerificationCodeIssued {
    /// Past `CODE_LIFETIME` at `now`, as the code it carries (D24): the
    /// code no longer confirms, so it is not worth delivering (D48). A `now`
    /// before the issue (a clock that went back) counts as no time passed.
    pub fn is_expired(&self, now: SystemTime) -> bool {
        now.duration_since(self.issued_at)
            .is_ok_and(|age| age > CODE_LIFETIME)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn issued_at() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }

    fn issued() -> VerificationCodeIssued {
        VerificationCodeIssued {
            account_id: AccountId::new("id-ana".to_string()),
            email: Email::new("ana@example.com".to_string()).expect("a valid email"),
            sealed_code: SealedCode::new(b"sealed".to_vec()),
            issued_at: issued_at(),
        }
    }

    /// D24, D48: at exactly `CODE_LIFETIME` the code still confirms, so
    /// the event is still worth delivering.
    #[test]
    fn is_not_expired_up_to_the_lifetime_of_the_code() {
        assert!(!issued().is_expired(issued_at()));
        assert!(!issued().is_expired(issued_at() + CODE_LIFETIME));
    }

    #[test]
    fn is_expired_past_the_lifetime_of_the_code() {
        assert!(issued().is_expired(issued_at() + CODE_LIFETIME + Duration::from_secs(1)));
    }

    #[test]
    fn a_clock_that_went_back_is_not_expired() {
        assert!(!issued().is_expired(issued_at() - Duration::from_secs(1)));
    }
}
