//! Cuentas de prueba del dominio: código de primera clase, como
//! `application::testing`. Disponibles para los tests de este crate y, con la
//! feature `testing`, para los de otros crates.

use super::{
    Account, account_factory::AccountFactory, account_id::AccountId, account_status::AccountStatus,
    code_digest::CodeDigest, email::Email, hashed_password::HashedPassword,
    pending_code::PendingCode, sealed_code::SealedCode, username::Username,
};
use std::time::{Duration, SystemTime};

const DUMMY_HASH: &str =
    "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

impl AccountFactory {
    /// Pending verification with the code 123123, issued at `issued_at()`.
    pub fn dummy_account() -> Account {
        Self::account("john_doe", "john@example.com", Self::pending(123_123))
    }

    pub fn dummy_account_with_status(status: AccountStatus) -> Account {
        Self::account("dummy", "dummy@example.com", status)
    }

    /// When the codes of `pending` were issued: a fixed instant, so that a
    /// test sets its clock relative to it.
    pub fn issued_at() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }

    /// The digest of the tests for `code`: its four bytes, big-endian, and
    /// zeros. It is the one `SpyVerificationCodeHashingAdapter` answers
    /// (`bizmoune_application::testing`), and a test there checks they match.
    pub fn digest_of(code: u32) -> CodeDigest {
        let mut bytes = [0; CodeDigest::LEN];
        bytes[..4].copy_from_slice(&code.to_be_bytes());
        CodeDigest::new(bytes)
    }

    /// The sealed code of the tests for `code`: `fake-sealed:` and the code
    /// XOR `0xa5a5a5a5`, in hex, so that the digits do not show. It is
    /// the one `FixedVerificationCodeSealingAdapter` seals
    /// (`bizmoune_application::testing`), and a test there checks they match.
    /// Not cryptographic: only for tests.
    pub fn sealed_of(code: u32) -> SealedCode {
        SealedCode::new(format!("fake-sealed:{:08x}", code ^ 0xa5a5_a5a5).into_bytes())
    }

    /// `Registered`, waiting for `code`, issued at `issued_at()` and with no
    /// failed attempts.
    pub fn pending(code: u32) -> AccountStatus {
        Self::pending_with(code, Self::issued_at(), 0)
    }

    /// `Registered`, waiting for `code`, issued at `issued_at` and with
    /// `failed_attempts`.
    pub fn pending_with(code: u32, issued_at: SystemTime, failed_attempts: u8) -> AccountStatus {
        AccountStatus::Registered {
            pending: PendingCode::restore(Self::digest_of(code), issued_at, failed_attempts),
        }
    }

    fn account(username: &str, email: &str, status: AccountStatus) -> Account {
        Account::restore(
            AccountId::new(format!("id-{username}")),
            Username::new(username.to_string()).expect("invariante: username de prueba válido"),
            Email::new(email.to_string()).expect("invariante: email de prueba válido"),
            HashedPassword::new(DUMMY_HASH.to_string()).expect("invariante: hash de prueba válido"),
            status,
            0,
        )
    }
}

impl Account {
    /// The same account, as if loaded at `version` (D26): for doubles and
    /// tests that play the store. Production rebuilds it with `restore`.
    pub fn at_version(self, version: u64) -> Self {
        Self { version, ..self }
    }

    /// The same account with `status`: for tests that play another use
    /// case's save (D26). Production changes it through its behaviour.
    pub fn with_status(self, status: AccountStatus) -> Self {
        Self { status, ..self }
    }
}
