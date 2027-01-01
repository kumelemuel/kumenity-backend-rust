pub mod account_factory;
pub mod account_id;
pub mod account_status;
pub mod code_digest;
pub mod code_validation;
pub mod confirmation;
pub mod email;
pub mod hashed_password;
pub mod pending_code;
pub mod sealed_code;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod username;

use self::{
    account_factory::AccountDraft, account_id::AccountId, account_status::AccountStatus,
    code_digest::CodeDigest, confirmation::Confirmation, email::Email,
    hashed_password::HashedPassword, pending_code::PendingCode, sealed_code::SealedCode,
    username::Username,
};
use super::super::{
    errors::{AccountCodeRenewalError, AccountConfirmationError, CannotAuthenticate},
    events::{AccountEvent, VerificationCodeIssued},
};
use kernel::{AggregateRoot, Entity};
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct Account {
    id: AccountId,
    username: Username,
    email: Email,
    password: HashedPassword,
    status: AccountStatus,
    /// Con qué versión se cargó (D26): `save` solo guarda si sigue siendo la
    /// del almacén. Un alta nace con 0.
    version: u64,
    /// Lo que pasó desde que se cargó y todavía no se guardó (HEX-7, D48):
    /// el repositorio lo escribe en su outbox, en la misma transacción que la
    /// cuenta. Una cuenta reconstituida no tiene ninguno.
    events: Vec<AccountEvent>,
}

impl Entity for Account {}

impl AggregateRoot for Account {}

impl Account {
    fn new(
        id: AccountId,
        username: Username,
        email: Email,
        password: HashedPassword,
        status: AccountStatus,
        version: u64,
    ) -> Self {
        Self {
            id,
            username,
            email,
            password,
            status,
            version,
            events: Vec::new(),
        }
    }

    /// `self` with the event of a new code, sealed as `sealed`, issued at
    /// `now`.
    fn with_issued_code(mut self, sealed: SealedCode, now: SystemTime) -> Self {
        self.events.push(AccountEvent::VerificationCodeIssued(
            VerificationCodeIssued {
                account_id: self.id.clone(),
                email: self.email.clone(),
                sealed_code: sealed,
                issued_at: now,
            },
        ));
        self
    }

    /// A new registration: pending verification with the code of `digest`,
    /// issued at `now`, with every attempt left (D24, D25). The id comes from
    /// the `IdGenerator`, the code from the `VerificationCodeService` and its
    /// digest from the `VerificationCodeHashingService` (HEX-7.6, HEX-2.3):
    /// the domain draws none of them, and never sees the code. It registers
    /// the event of the code, sealed by the `VerificationCodeSealingService`
    /// for its delivery (D48).
    pub fn create(
        id: AccountId,
        draft: AccountDraft,
        password: HashedPassword,
        digest: CodeDigest,
        sealed: SealedCode,
        now: SystemTime,
    ) -> Self {
        Self::new(
            id,
            draft.username,
            draft.email,
            password,
            AccountStatus::Registered {
                pending: PendingCode::issue(digest, now),
            },
            0,
        )
        .with_issued_code(sealed, now)
    }

    /// An account as it was saved: the adapter rebuilds it from its value
    /// objects, without the rules of a registration (HEX-7.5), with the
    /// version it was saved with (D26), and without pending events.
    pub fn restore(
        id: AccountId,
        username: Username,
        email: Email,
        password: HashedPassword,
        status: AccountStatus,
        version: u64,
    ) -> Self {
        Self::new(id, username, email, password, status, version)
    }

    pub fn id(&self) -> &AccountId {
        &self.id
    }

    pub fn username(&self) -> &Username {
        &self.username
    }

    pub fn email(&self) -> &Email {
        &self.email
    }

    pub fn password(&self) -> &HashedPassword {
        &self.password
    }

    pub fn status(&self) -> &AccountStatus {
        &self.status
    }

    /// What happened since it was loaded and is not saved yet, in order
    /// (D48).
    pub fn pending_events(&self) -> &[AccountEvent] {
        &self.events
    }

    /// The version it was loaded with (D26). Saving it is the store's job:
    /// the aggregate never bumps it.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Only an active account signs in (HEX-7.2).
    pub fn authenticate(&self) -> Result<(), CannotAuthenticate> {
        if self.status.can_authenticate() {
            Ok(())
        } else {
            Err(CannotAuthenticate)
        }
    }

    /// Confirms the registration with the digest of the submitted code, at
    /// `now`; `self` stays as it was (HEX-7.3).
    ///
    /// - An account no longer pending is `AlreadyVerified`, whatever the
    ///   code (D21).
    /// - A code past `CODE_LIFETIME` or out of attempts is `CodeExpired`,
    ///   even the right one (D29). Nothing changes, so nothing is counted.
    /// - The right code is `Confirmed`, with the active account.
    /// - A wrong code counts a failed attempt (D25): `WrongCode`, or
    ///   `Exhausted` if it was the last one. Both carry the account to save.
    pub fn confirm(
        &self,
        submitted: &CodeDigest,
        now: SystemTime,
    ) -> Result<Confirmation, AccountConfirmationError> {
        let AccountStatus::Registered { pending } = self.status else {
            return Err(AccountConfirmationError::AlreadyVerified);
        };
        if pending.is_spent(now) {
            return Err(AccountConfirmationError::CodeExpired);
        }
        if pending.matches(submitted) {
            return Ok(Confirmation::Confirmed(Self {
                status: AccountStatus::Active,
                ..self.clone()
            }));
        }

        let pending = pending.with_failed_attempt();
        let account = Self {
            status: AccountStatus::Registered { pending },
            ..self.clone()
        };
        Ok(if pending.is_exhausted() {
            Confirmation::Exhausted(account)
        } else {
            Confirmation::WrongCode(account)
        })
    }

    /// Replaces the pending code with the one of `digest`, issued at `now`
    /// and with every attempt left (D23, D25), and returns the account with
    /// the event of the new code, sealed as `sealed` (D48); `self` stays as
    /// it was (HEX-7.3). The previous code no longer confirms. An account no
    /// longer pending is `AlreadyVerified` (D21).
    pub fn renew_code(
        &self,
        digest: CodeDigest,
        sealed: SealedCode,
        now: SystemTime,
    ) -> Result<Self, AccountCodeRenewalError> {
        match self.status {
            AccountStatus::Registered { .. } => Ok(Self {
                status: AccountStatus::Registered {
                    pending: PendingCode::issue(digest, now),
                },
                ..self.clone()
            }
            .with_issued_code(sealed, now)),
            AccountStatus::Active => Err(AccountCodeRenewalError::AlreadyVerified),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        account_factory::AccountFactory,
        pending_code::{CODE_LIFETIME, MAX_FAILED_ATTEMPTS},
        *,
    };
    use crate::events::{AccountEvent, VerificationCodeIssued};
    use std::time::Duration;

    const CODE: u32 = 123_123;
    const WRONG: u32 = 321_321;

    fn digest(code: u32) -> CodeDigest {
        AccountFactory::digest_of(code)
    }

    /// `seconds` after the code of `AccountFactory::pending` was issued.
    fn after(seconds: u64) -> SystemTime {
        AccountFactory::issued_at() + Duration::from_secs(seconds)
    }

    fn pending_with(failed_attempts: u8) -> Account {
        AccountFactory::dummy_account_with_status(AccountFactory::pending_with(
            CODE,
            AccountFactory::issued_at(),
            failed_attempts,
        ))
    }

    fn failed_attempts(account: &Account) -> u8 {
        match account.status() {
            AccountStatus::Registered { pending } => pending.failed_attempts(),
            AccountStatus::Active => panic!("invariante: la cuenta del caso sigue pendiente"),
        }
    }

    fn draft() -> AccountDraft {
        AccountFactory::draft(
            "john_doe".to_string(),
            "john@example.com".to_string(),
            "password123",
        )
        .expect("invariante: borrador de prueba válido")
    }

    fn created(code: u32, now: SystemTime) -> Account {
        Account::create(
            AccountId::new("acc-7".to_string()),
            draft(),
            HashedPassword::new("x".repeat(60)).expect("invariante: hash de prueba válido"),
            digest(code),
            sealed(code),
            now,
        )
    }

    fn sealed(code: u32) -> SealedCode {
        AccountFactory::sealed_of(code)
    }

    /// The event of a new code for `account`, sealed for `code`, at `now`.
    fn issued(account: &Account, code: u32, now: SystemTime) -> AccountEvent {
        AccountEvent::VerificationCodeIssued(VerificationCodeIssued {
            account_id: account.id().clone(),
            email: account.email().clone(),
            sealed_code: sealed(code),
            issued_at: now,
        })
    }

    #[test]
    fn debug_prints_neither_the_hash_nor_the_pending_digest() {
        let mut bytes = [0xab; CodeDigest::LEN];
        bytes[0] = 0xcd;
        let account = Account::restore(
            AccountId::new("acc-1".to_string()),
            Username::new("john_doe".to_string()).expect("invariante: username de prueba válido"),
            Email::new("john@example.com".to_string()).expect("invariante: email de prueba válido"),
            HashedPassword::new(format!("$argon2id$secreto{}", "x".repeat(50)))
                .expect("invariante: hash de prueba válido"),
            AccountStatus::Registered {
                pending: PendingCode::issue(CodeDigest::new(bytes), after(0)),
            },
            0,
        );

        let debug = format!("{account:?}");

        assert!(debug.contains("john_doe"), "{debug}");
        assert!(!debug.contains("secreto"), "{debug}");
        assert!(!debug.contains("171"), "{debug}");
        assert!(!debug.contains("205"), "{debug}");
        assert!(!debug.to_lowercase().contains("abab"), "{debug}");
    }

    #[test]
    fn create_uses_the_given_id_and_issues_the_code_now_with_every_attempt() {
        let account = created(456_456, after(42));

        assert_eq!(account.id().as_str(), "acc-7");
        assert_eq!(
            *account.status(),
            AccountStatus::Registered {
                pending: PendingCode::issue(digest(456_456), after(42)),
            }
        );
        assert_eq!(failed_attempts(&account), 0);
    }

    #[test]
    fn create_keeps_the_drafted_username_and_email() {
        let draft = draft();

        let account = created(CODE, after(0));

        assert_eq!(account.username(), draft.username());
        assert_eq!(account.email(), draft.email());
    }

    /// D26: a registration starts at version 0.
    #[test]
    fn create_starts_at_version_zero() {
        assert_eq!(created(CODE, after(0)).version(), 0);
    }

    #[test]
    fn registering_user_starts_in_registered_status() {
        let user = AccountFactory::dummy_account();

        assert!(matches!(user.status(), AccountStatus::Registered { .. }));
    }

    #[test]
    fn registered_account_cannot_authenticate() {
        let account = AccountFactory::dummy_account();

        assert_eq!(account.authenticate(), Err(CannotAuthenticate));
    }

    #[test]
    fn active_account_can_authenticate() {
        let account = AccountFactory::dummy_account_with_status(AccountStatus::Active);

        assert_eq!(account.authenticate(), Ok(()));
    }

    #[test]
    fn restored_account_preserves_status() {
        let account = Account::restore(
            AccountId::new("acc-1".to_string()),
            Username::new("john_doe".to_string()).expect("invariante: username de prueba válido"),
            Email::new("john@example.com".to_string()).expect("invariante: email de prueba válido"),
            HashedPassword::new("x".repeat(60)).expect("invariante: hash de prueba válido"),
            AccountStatus::Active,
            7,
        );

        assert_eq!(account.status(), &AccountStatus::Active);
        assert_eq!(account.version(), 7);
    }

    // ---------- confirm ----------

    #[test]
    fn the_right_code_in_time_confirms_and_leaves_the_original_untouched() {
        let account = AccountFactory::dummy_account();

        let outcome = account.confirm(&digest(CODE), after(60));

        let Ok(Confirmation::Confirmed(confirmed)) = outcome else {
            panic!("the right code in time confirms: {outcome:?}");
        };
        assert_eq!(*confirmed.status(), AccountStatus::Active);
        assert_eq!(confirmed.id(), account.id());
        assert_eq!(*account.status(), AccountFactory::pending(CODE));
    }

    /// D24: at exactly 30 minutes the code still confirms.
    #[test]
    fn the_right_code_confirms_at_exactly_thirty_minutes() {
        let outcome =
            AccountFactory::dummy_account().confirm(&digest(CODE), after(CODE_LIFETIME.as_secs()));

        assert!(
            matches!(outcome, Ok(Confirmation::Confirmed(_))),
            "{outcome:?}"
        );
    }

    /// D24, D29: one second past 30 minutes, even the right code is
    /// `CodeExpired`.
    #[test]
    fn the_right_code_past_thirty_minutes_is_code_expired() {
        let outcome = AccountFactory::dummy_account()
            .confirm(&digest(CODE), after(CODE_LIFETIME.as_secs() + 1));

        assert_eq!(outcome.err(), Some(AccountConfirmationError::CodeExpired));
    }

    /// An expired code counts no attempt: there is nothing to save.
    #[test]
    fn a_wrong_code_past_thirty_minutes_is_code_expired() {
        let outcome = AccountFactory::dummy_account()
            .confirm(&digest(WRONG), after(CODE_LIFETIME.as_secs() + 1));

        assert_eq!(outcome.err(), Some(AccountConfirmationError::CodeExpired));
    }

    /// D25: a wrong code counts a failed attempt, in the account to save.
    #[test]
    fn a_wrong_code_counts_a_failed_attempt() {
        let account = AccountFactory::dummy_account();

        let outcome = account.confirm(&digest(WRONG), after(60));

        let Ok(Confirmation::WrongCode(counted)) = outcome else {
            panic!("a wrong code in time is WrongCode: {outcome:?}");
        };
        assert_eq!(failed_attempts(&counted), 1);
        assert_eq!(failed_attempts(&account), 0);
        assert_eq!(counted.id(), account.id());
    }

    /// D25: with three failed, the fourth still leaves an attempt.
    #[test]
    fn the_fourth_failed_attempt_is_still_wrong_code() {
        let outcome = pending_with(3).confirm(&digest(WRONG), after(60));

        let Ok(Confirmation::WrongCode(counted)) = outcome else {
            panic!("the fourth failed attempt is WrongCode: {outcome:?}");
        };
        assert_eq!(failed_attempts(&counted), 4);
    }

    /// D25, D29: the fifth failed attempt spends the code: `Exhausted`, with
    /// the account to save.
    #[test]
    fn the_fifth_failed_attempt_exhausts_the_code() {
        let outcome = pending_with(MAX_FAILED_ATTEMPTS - 1).confirm(&digest(WRONG), after(60));

        let Ok(Confirmation::Exhausted(spent)) = outcome else {
            panic!("the fifth failed attempt is Exhausted: {outcome:?}");
        };
        assert_eq!(failed_attempts(&spent), MAX_FAILED_ATTEMPTS);
    }

    /// Five wrong codes in a row, from a new code: four `WrongCode`, then
    /// `Exhausted`, then even the right one is `CodeExpired`.
    #[test]
    fn five_wrong_codes_in_a_row_spend_the_code() {
        let mut account = AccountFactory::dummy_account();
        for attempt in 1..=4 {
            account = match account.confirm(&digest(WRONG), after(attempt)) {
                Ok(Confirmation::WrongCode(counted)) => counted,
                other => panic!("attempt {attempt}: {other:?}"),
            };
        }

        let fifth = account.confirm(&digest(WRONG), after(5));
        let Ok(Confirmation::Exhausted(spent)) = fifth else {
            panic!("the fifth is Exhausted: {fifth:?}");
        };

        assert_eq!(
            spent.confirm(&digest(CODE), after(6)).err(),
            Some(AccountConfirmationError::CodeExpired)
        );
    }

    /// D29: a spent code refuses even the right code, in time.
    #[test]
    fn the_right_code_after_the_attempts_ran_out_is_code_expired() {
        let outcome = pending_with(MAX_FAILED_ATTEMPTS).confirm(&digest(CODE), after(60));

        assert_eq!(outcome.err(), Some(AccountConfirmationError::CodeExpired));
    }

    /// D21: an account no longer pending is told apart from a wrong code.
    #[test]
    fn an_active_account_is_already_verified_whatever_the_code() {
        let user = AccountFactory::dummy_account_with_status(AccountStatus::Active);

        for code in [CODE, WRONG] {
            assert_eq!(
                user.confirm(&digest(code), after(60)).err(),
                Some(AccountConfirmationError::AlreadyVerified)
            );
        }
    }

    /// D26: confirming does not bump the version; the store does on save.
    #[test]
    fn confirm_keeps_the_loaded_version() {
        let account = AccountFactory::dummy_account().at_version(4);

        let Ok(Confirmation::Confirmed(confirmed)) = account.confirm(&digest(CODE), after(60))
        else {
            panic!("invariante: el código de dummy_account confirma");
        };
        let Ok(Confirmation::WrongCode(counted)) = account.confirm(&digest(WRONG), after(60))
        else {
            panic!("invariante: otro código es WrongCode");
        };

        assert_eq!(confirmed.version(), 4);
        assert_eq!(counted.version(), 4);
    }

    // ---------- renew_code ----------

    /// D23: the renewed code confirms, and the previous one no longer does.
    #[test]
    fn renewing_the_code_invalidates_the_previous_one() {
        let account = AccountFactory::dummy_account();

        let renewed = account
            .renew_code(digest(654_321), sealed(654_321), after(60))
            .expect("a pending account renews its code");

        assert!(matches!(
            renewed.confirm(&digest(CODE), after(61)),
            Ok(Confirmation::WrongCode(_))
        ));
        assert!(matches!(
            renewed.confirm(&digest(654_321), after(61)),
            Ok(Confirmation::Confirmed(_))
        ));
    }

    /// D25: the new code brings its five attempts, even after the previous
    /// one ran out.
    #[test]
    fn renewing_resets_the_failed_attempts() {
        let spent = pending_with(MAX_FAILED_ATTEMPTS);

        let renewed = spent
            .renew_code(digest(654_321), sealed(654_321), after(60))
            .expect("a pending account renews its code");

        assert_eq!(failed_attempts(&renewed), 0);
        assert!(matches!(
            renewed.confirm(&digest(654_321), after(61)),
            Ok(Confirmation::Confirmed(_))
        ));
    }

    /// D24: the new code counts its 30 minutes from the renewal, even after
    /// the previous one expired.
    #[test]
    fn renewing_restarts_the_expiry() {
        let renewal = after(CODE_LIFETIME.as_secs() + 600);
        let renewed = AccountFactory::dummy_account()
            .renew_code(digest(654_321), sealed(654_321), renewal)
            .expect("a pending account renews its code");

        assert!(matches!(
            renewed.confirm(&digest(654_321), renewal + CODE_LIFETIME),
            Ok(Confirmation::Confirmed(_))
        ));
        assert_eq!(
            renewed
                .confirm(
                    &digest(654_321),
                    renewal + CODE_LIFETIME + Duration::from_secs(1)
                )
                .err(),
            Some(AccountConfirmationError::CodeExpired)
        );
    }

    #[test]
    fn renew_code_leaves_the_original_untouched_and_keeps_the_version() {
        let account = AccountFactory::dummy_account().at_version(3);

        let renewed = account
            .renew_code(digest(654_321), sealed(654_321), after(60))
            .expect("a pending account renews its code");

        assert_eq!(*account.status(), AccountFactory::pending(CODE));
        assert_eq!(
            *renewed.status(),
            AccountFactory::pending_with(654_321, after(60), 0)
        );
        assert_eq!(renewed.id(), account.id());
        assert_eq!(renewed.version(), 3);
    }

    /// D21: an active account has no code to renew.
    #[test]
    fn an_active_account_cannot_renew_its_code() {
        let account = AccountFactory::dummy_account_with_status(AccountStatus::Active);

        assert_eq!(
            account
                .renew_code(digest(654_321), sealed(654_321), after(60))
                .err(),
            Some(AccountCodeRenewalError::AlreadyVerified)
        );
    }

    // ---------- events (D48) ----------

    /// A registration registers its code: the outbox delivers it.
    #[test]
    fn create_registers_the_issued_code() {
        let account = created(CODE, after(0));

        assert_eq!(account.pending_events(), [issued(&account, CODE, after(0))]);
    }

    /// A resend registers the new code, not the previous one.
    #[test]
    fn renew_code_registers_the_new_code() {
        let account = AccountFactory::dummy_account();

        let renewed = account
            .renew_code(digest(654_321), sealed(654_321), after(60))
            .expect("a pending account renews its code");

        assert_eq!(
            renewed.pending_events(),
            [issued(&account, 654_321, after(60))]
        );
        assert!(account.pending_events().is_empty());
    }

    /// Rebuilding from the store emits nothing (HEX-7.5).
    #[test]
    fn restore_has_no_pending_events() {
        assert!(AccountFactory::dummy_account().pending_events().is_empty());
    }

    /// A confirmation is no new code: the events stay as they were.
    #[test]
    fn confirm_registers_no_event() {
        let account = AccountFactory::dummy_account();

        let Ok(Confirmation::Confirmed(confirmed)) = account.confirm(&digest(CODE), after(1))
        else {
            panic!("the right code confirms");
        };
        let Ok(Confirmation::WrongCode(counted)) = account.confirm(&digest(WRONG), after(1)) else {
            panic!("a wrong code counts");
        };

        assert!(confirmed.pending_events().is_empty());
        assert!(counted.pending_events().is_empty());
    }

    /// An active account renews nothing, so it registers nothing.
    #[test]
    fn a_refused_renewal_registers_no_event() {
        let account = AccountFactory::dummy_account_with_status(AccountStatus::Active);

        assert!(
            account
                .renew_code(digest(654_321), sealed(654_321), after(60))
                .is_err()
        );
        assert!(account.pending_events().is_empty());
    }
}
