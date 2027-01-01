use super::code_digest::CodeDigest;
use kernel::ValueObject;
use std::time::{Duration, SystemTime};

/// How long a code confirms after it was issued (D24). At exactly this age it
/// still confirms; past it, it has expired.
pub const CODE_LIFETIME: Duration = Duration::from_secs(30 * 60);

/// A code issued at `issued_at` is past its life at `now` (D24): older than
/// `CODE_LIFETIME`. A `now` before the issue (a clock that went back)
/// counts as no time passed. The pending code and the event that carries it
/// to its delivery (D48) share this rule.
pub fn is_past_lifetime(issued_at: SystemTime, now: SystemTime) -> bool {
    now.duration_since(issued_at)
        .is_ok_and(|age| age > CODE_LIFETIME)
}

/// Failed attempts a code admits (D25). The one that reaches it spends the
/// code: from then on, not even the right code confirms.
pub const MAX_FAILED_ATTEMPTS: u8 = 5;

/// The code an account waits for: its digest (never the code, D24), when it
/// was issued and how many attempts failed against it (D25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingCode {
    digest: CodeDigest,
    issued_at: SystemTime,
    failed_attempts: u8,
}

impl ValueObject for PendingCode {}

impl PendingCode {
    /// A new code: issued at `issued_at`, with every attempt left.
    pub fn issue(digest: CodeDigest, issued_at: SystemTime) -> Self {
        Self::restore(digest, issued_at, 0)
    }

    /// A code as it was saved, with the attempts it already failed.
    pub fn restore(digest: CodeDigest, issued_at: SystemTime, failed_attempts: u8) -> Self {
        Self {
            digest,
            issued_at,
            failed_attempts,
        }
    }

    pub fn digest(&self) -> &CodeDigest {
        &self.digest
    }

    pub fn issued_at(&self) -> SystemTime {
        self.issued_at
    }

    pub fn failed_attempts(&self) -> u8 {
        self.failed_attempts
    }

    pub(super) fn matches(&self, submitted: &CodeDigest) -> bool {
        self.digest == *submitted
    }

    /// Expired or exhausted at `now`: it no longer confirms (D29). A `now`
    /// before the issue (a clock that went back) counts as no time passed.
    pub(super) fn is_spent(&self, now: SystemTime) -> bool {
        is_past_lifetime(self.issued_at, now) || self.is_exhausted()
    }

    pub(super) fn is_exhausted(&self) -> bool {
        self.failed_attempts >= MAX_FAILED_ATTEMPTS
    }

    /// The same code with one more failed attempt.
    pub(super) fn with_failed_attempt(self) -> Self {
        Self {
            failed_attempts: self.failed_attempts.saturating_add(1),
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn issued() -> PendingCode {
        PendingCode::issue(
            CodeDigest::new([1; CodeDigest::LEN]),
            SystemTime::UNIX_EPOCH,
        )
    }

    #[test]
    fn a_new_code_has_no_failed_attempts() {
        assert_eq!(issued().failed_attempts(), 0);
    }

    #[test]
    fn debug_does_not_print_the_digest_bytes() {
        let shown = format!("{:?}", issued());

        assert!(shown.contains("CodeDigest(<oculto>)"), "{shown}");
        assert!(!shown.contains("[1, 1"), "{shown}");
    }

    #[test]
    fn a_clock_that_went_back_does_not_expire_the_code() {
        let code = PendingCode::issue(
            CodeDigest::new([1; CodeDigest::LEN]),
            SystemTime::UNIX_EPOCH + Duration::from_secs(60),
        );

        assert!(!code.is_spent(SystemTime::UNIX_EPOCH));
    }
}
