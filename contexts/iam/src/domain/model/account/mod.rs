pub mod account_factory;
pub mod account_id;
pub mod account_status;
pub mod code_validation;
pub mod email;
pub mod hashed_password;
pub mod username;

use crate::domain::{
    errors::{CannotAuthenticate, InvalidVerification},
    model::account::{
        account_factory::AccountDraft, account_id::AccountId, account_status::AccountStatus,
        code_validation::CodeValidation, email::Email, hashed_password::HashedPassword,
        username::Username,
    },
};
use shared::{AggregateRoot, Entity};

#[derive(Debug, Clone)]
pub struct Account {
    id: AccountId,
    username: Username,
    email: Email,
    password: HashedPassword,
    status: AccountStatus,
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
    ) -> Self {
        Self {
            id,
            username,
            email,
            password,
            status,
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
        )
    }

    /// An account as it was saved: the adapter rebuilds it from its value
    /// objects, without the rules of a registration (HEX-7.5).
    pub fn restore(
        id: AccountId,
        username: Username,
        email: Email,
        password: HashedPassword,
        status: AccountStatus,
    ) -> Self {
        Self::new(id, username, email, password, status)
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

    /// Only an active account signs in (HEX-7.2).
    pub fn authenticate(&self) -> Result<(), CannotAuthenticate> {
        if self.status.can_authenticate() {
            Ok(())
        } else {
            Err(CannotAuthenticate)
        }
    }

    /// Confirms the registration with the delivered `code` and returns the
    /// active account; `self` stays as it was (HEX-7.3).
    pub fn confirm(&self, code: CodeValidation) -> Result<Self, InvalidVerification> {
        match self.status {
            AccountStatus::Registered { code_validation } if code_validation == code => {
                // `can_transition_to` always admits Registered → Active: a
                // failure here is a bug, not a client error (ERR-1.4).
                let status = self
                    .status
                    .transition_to(AccountStatus::Active)
                    .expect("invariante: Registered→Active siempre es válida");
                Ok(Self {
                    status,
                    ..self.clone()
                })
            }
            // A wrong code and an account no longer pending are the same
            // answer (D1).
            _ => Err(InvalidVerification),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::model::account::account_factory::AccountFactory;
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
    fn non_active_accounts_cannot_authenticate() {
        for status in [
            AccountStatus::Suspended,
            AccountStatus::Deactivated,
            AccountStatus::Deleted,
        ] {
            let account = AccountFactory::dummy_account_with_status(status);

            assert_eq!(
                account.authenticate(),
                Err(CannotAuthenticate),
                "{status:?}"
            );
        }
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

    #[test]
    fn should_not_allow_confirmation_from_non_registered_states() {
        let states = vec![
            AccountStatus::Active,
            AccountStatus::Suspended,
            AccountStatus::Deactivated,
            AccountStatus::Deleted,
        ];

        let code = CodeValidation::new(123123).unwrap();

        for state in states {
            let user = AccountFactory::dummy_account_with_status(state);
            let result = user.confirm(code);
            assert!(result.is_err());
        }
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

        assert!(user.confirm(code).is_err());
    }

    #[test]
    fn restored_account_preserves_status() {
        let account = Account::restore(
            AccountId::new("acc-1".to_string()),
            Username::new("john_doe".to_string()).expect("invariante: username de prueba válido"),
            Email::new("john@example.com".to_string()).expect("invariante: email de prueba válido"),
            HashedPassword::new("x".repeat(60)).expect("invariante: hash de prueba válido"),
            AccountStatus::Suspended,
        );

        assert_eq!(account.status(), &AccountStatus::Suspended);
    }
}
