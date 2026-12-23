pub mod account_factory;
pub mod account_id;
pub mod account_status;
pub mod code_validation;
pub mod email;
pub mod hashed_password;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
pub mod username;

use self::{
    account_factory::AccountDraft, account_id::AccountId, account_status::AccountStatus,
    code_validation::CodeValidation, email::Email, hashed_password::HashedPassword,
    username::Username,
};
use super::super::errors::{AccountCodeRenewalError, AccountConfirmationError, CannotAuthenticate};
use kernel::{AggregateRoot, Entity};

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
        }
    }

    /// A new registration: pending verification with `code`. The id comes
    /// from the `IdGenerator` and the code from the `VerificationCodeService`
    /// (HEX-7.6, HEX-2.3): the domain draws neither.
    pub fn create(
        id: AccountId,
        draft: AccountDraft,
        password: HashedPassword,
        code: CodeValidation,
    ) -> Self {
        Self::new(
            id,
            draft.username,
            draft.email,
            password,
            AccountStatus::Registered {
                code_validation: code,
            },
            0,
        )
    }

    /// An account as it was saved: the adapter rebuilds it from its value
    /// objects, without the rules of a registration (HEX-7.5), with the
    /// version it was saved with (D26).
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

    /// Confirms the registration with the delivered `code` and returns the
    /// active account; `self` stays as it was (HEX-7.3). An account no
    /// longer pending is `AlreadyVerified`, whatever the code (D21).
    pub fn confirm(&self, code: CodeValidation) -> Result<Self, AccountConfirmationError> {
        match self.status {
            AccountStatus::Registered { code_validation } if code_validation == code => Ok(Self {
                status: AccountStatus::Active,
                ..self.clone()
            }),
            AccountStatus::Registered { .. } => Err(AccountConfirmationError::WrongCode),
            AccountStatus::Active => Err(AccountConfirmationError::AlreadyVerified),
        }
    }

    /// Replaces the pending code with `code` and returns the account; `self`
    /// stays as it was (HEX-7.3). The previous code no longer confirms
    /// (D23). An account no longer pending is `AlreadyVerified` (D21). The
    /// code comes from the `VerificationCodeService`, as in `create`.
    pub fn renew_code(&self, code: CodeValidation) -> Result<Self, AccountCodeRenewalError> {
        match self.status {
            AccountStatus::Registered { .. } => Ok(Self {
                status: AccountStatus::Registered {
                    code_validation: code,
                },
                ..self.clone()
            }),
            AccountStatus::Active => Err(AccountCodeRenewalError::AlreadyVerified),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{account_factory::AccountFactory, *};

    #[test]
    fn debug_prints_neither_the_hash_nor_the_pending_code() {
        let account = Account::restore(
            AccountId::new("acc-1".to_string()),
            Username::new("john_doe".to_string()).expect("invariante: username de prueba válido"),
            Email::new("john@example.com".to_string()).expect("invariante: email de prueba válido"),
            HashedPassword::new(format!("$argon2id$secreto{}", "x".repeat(50)))
                .expect("invariante: hash de prueba válido"),
            AccountFactory::pending(654_321),
            0,
        );

        let debug = format!("{account:?}");

        assert!(debug.contains("john_doe"), "{debug}");
        assert!(!debug.contains("secreto"), "{debug}");
        assert!(!debug.contains("654321"), "{debug}");
    }
    #[test]
    fn create_uses_the_given_id_and_code() {
        let draft = AccountFactory::draft(
            "john_doe".to_string(),
            "john@example.com".to_string(),
            "password123",
        )
        .expect("invariante: borrador de prueba válido");
        let code = CodeValidation::new(456_456).expect("invariante: código de prueba válido");

        let account = Account::create(
            AccountId::new("acc-7".to_string()),
            draft,
            HashedPassword::new("x".repeat(60)).expect("invariante: hash de prueba válido"),
            code,
        );

        assert_eq!(account.id().as_str(), "acc-7");
        assert_eq!(
            *account.status(),
            AccountStatus::Registered {
                code_validation: code
            }
        );
    }

    #[test]
    fn create_keeps_the_drafted_username_and_email() {
        let draft = AccountFactory::draft(
            "john_doe".to_string(),
            "john@example.com".to_string(),
            "password123",
        )
        .expect("invariante: borrador de prueba válido");

        let account = Account::create(
            AccountId::new("acc-1".to_string()),
            draft.clone(),
            HashedPassword::new("x".repeat(60)).expect("invariante: hash de prueba válido"),
            CodeValidation::new(123_123).expect("invariante: código de prueba válido"),
        );

        assert_eq!(account.username(), draft.username());
        assert_eq!(account.email(), draft.email());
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
    fn confirm_returns_the_active_account_and_leaves_the_original_untouched() {
        let account = AccountFactory::dummy_account_with_status(AccountFactory::pending(123_123));

        let confirmed = account
            .confirm(CodeValidation::new(123_123).expect("invariante: código de prueba válido"))
            .expect("confirm with the delivered code");

        assert_eq!(*confirmed.status(), AccountStatus::Active);
        assert_eq!(confirmed.id(), account.id());
        assert_eq!(*account.status(), AccountFactory::pending(123_123));
    }

    /// D21: an account no longer pending is told apart from a wrong code.
    #[test]
    fn should_not_allow_confirmation_from_non_registered_states() {
        let user = AccountFactory::dummy_account_with_status(AccountStatus::Active);
        let code = CodeValidation::new(123123).unwrap();

        assert_eq!(
            user.confirm(code).err(),
            Some(AccountConfirmationError::AlreadyVerified)
        );
    }

    #[test]
    fn registered_user_can_be_confirmed_with_correct_code_validation() {
        let user = AccountFactory::dummy_account_with_status(AccountFactory::pending(123_123));

        let code = CodeValidation::new(123123).unwrap();

        assert!(user.confirm(code).is_ok());
    }

    #[test]
    fn registered_user_cannot_be_confirmed_with_invalid_code_validation() {
        let user = AccountFactory::dummy_account();

        let code = CodeValidation::new(321321).unwrap();

        assert_eq!(
            user.confirm(code).err(),
            Some(AccountConfirmationError::WrongCode)
        );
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

    /// D26: a registration starts at version 0.
    #[test]
    fn create_starts_at_version_zero() {
        let draft = AccountFactory::draft(
            "john_doe".to_string(),
            "john@example.com".to_string(),
            "password123",
        )
        .expect("invariante: borrador de prueba válido");

        let account = Account::create(
            AccountId::new("acc-1".to_string()),
            draft,
            HashedPassword::new("x".repeat(60)).expect("invariante: hash de prueba válido"),
            CodeValidation::new(123_123).expect("invariante: código de prueba válido"),
        );

        assert_eq!(account.version(), 0);
    }

    fn code(value: u32) -> CodeValidation {
        CodeValidation::new(value).expect("invariante: código de prueba válido")
    }

    /// D23: the renewed code confirms, and the previous one no longer does.
    #[test]
    fn renewing_the_code_invalidates_the_previous_one() {
        let account = AccountFactory::dummy_account_with_status(AccountFactory::pending(123_123));

        let renewed = account
            .renew_code(code(654_321))
            .expect("a pending account renews its code");

        assert_eq!(
            renewed.confirm(code(123_123)).err(),
            Some(AccountConfirmationError::WrongCode)
        );
        assert_eq!(
            *renewed
                .confirm(code(654_321))
                .expect("the renewed code confirms")
                .status(),
            AccountStatus::Active
        );
    }

    #[test]
    fn renew_code_leaves_the_original_untouched_and_keeps_the_version() {
        let account = AccountFactory::dummy_account_with_status(AccountFactory::pending(123_123))
            .at_version(3);

        let renewed = account
            .renew_code(code(654_321))
            .expect("a pending account renews its code");

        assert_eq!(*account.status(), AccountFactory::pending(123_123));
        assert_eq!(*renewed.status(), AccountFactory::pending(654_321));
        assert_eq!(renewed.id(), account.id());
        assert_eq!(renewed.version(), 3);
    }

    /// D21: an active account has no code to renew.
    #[test]
    fn an_active_account_cannot_renew_its_code() {
        let account = AccountFactory::dummy_account_with_status(AccountStatus::Active);

        assert_eq!(
            account.renew_code(code(654_321)).err(),
            Some(AccountCodeRenewalError::AlreadyVerified)
        );
    }

    /// D26: confirming does not bump the version; the store does on save.
    #[test]
    fn confirm_keeps_the_loaded_version() {
        let account = AccountFactory::dummy_account_with_status(AccountFactory::pending(123_123))
            .at_version(4);

        let confirmed = account
            .confirm(CodeValidation::new(123_123).expect("invariante: código de prueba válido"))
            .expect("confirm with the delivered code");

        assert_eq!(confirmed.version(), 4);
    }
}
