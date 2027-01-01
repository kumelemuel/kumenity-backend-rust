use super::pending_code::PendingCode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountStatus {
    /// Waiting for the code of `pending` (D24, D25).
    Registered {
        pending: PendingCode,
    },
    Active,
}

impl AccountStatus {
    pub fn can_authenticate(&self) -> bool {
        matches!(self, AccountStatus::Active)
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            AccountStatus::Registered { .. } => "registered",
            AccountStatus::Active => "active",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{super::code_digest::CodeDigest, *};
    use std::time::SystemTime;

    #[test]
    fn only_active_user_can_authenticate() {
        let pending = PendingCode::issue(
            CodeDigest::new([1; CodeDigest::LEN]),
            SystemTime::UNIX_EPOCH,
        );
        assert!(AccountStatus::Active.can_authenticate());
        assert!(!AccountStatus::Registered { pending }.can_authenticate());
    }
}
