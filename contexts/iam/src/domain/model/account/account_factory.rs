use super::{
    super::super::{errors::AccountCreationError, services::password_policy::PasswordPolicy},
    email::Email,
    username::Username,
};

/// What a registration asks for, already checked against the rules of the
/// domain: the password policy, and the username and email as normalized
/// value objects. It is the only way through `Account::create`; that the
/// hash comes from the password the policy accepted is up to the caller.
///
/// The raw password is not kept: once the policy accepts it, only its hash
/// goes into the account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountDraft {
    pub(super) username: Username,
    pub(super) email: Email,
}

impl AccountDraft {
    pub fn username(&self) -> &Username {
        &self.username
    }

    pub fn email(&self) -> &Email {
        &self.email
    }
}

#[derive(Debug, Clone)]
pub struct AccountFactory {}
impl AccountFactory {
    /// Checks the registration input in the order the contract fixes:
    /// password, username, email (`register_validates_password_before_username_and_email`).
    pub fn draft(
        username: String,
        email: String,
        raw_password: &str,
    ) -> Result<AccountDraft, AccountCreationError> {
        PasswordPolicy::validate(raw_password)?;
        let username = Username::new(username)?;
        let email = Email::new(email)?;

        Ok(AccountDraft { username, email })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::super::errors::{
            EmailError, UsernameError, password_policy::PasswordPolicyError,
        },
        *,
    };

    fn draft(
        username: &str,
        email: &str,
        password: &str,
    ) -> Result<AccountDraft, AccountCreationError> {
        AccountFactory::draft(username.into(), email.into(), password)
    }

    #[test]
    fn draft_rejects_short_password_with_password_variant() {
        let result = draft("john_doe", "john@example.com", "1234567");

        assert_eq!(
            result.err(),
            Some(AccountCreationError::Password(
                PasswordPolicyError::TooShort
            ))
        );
    }

    #[test]
    fn draft_rejects_invalid_username_with_username_variant() {
        let result = draft("ab", "john@example.com", "password123");

        assert_eq!(
            result.err(),
            Some(AccountCreationError::Username(UsernameError::Invalid))
        );
    }

    #[test]
    fn draft_rejects_invalid_email_with_email_variant() {
        let result = draft("john_doe", "not-an-email", "password123");

        assert_eq!(
            result.err(),
            Some(AccountCreationError::Email(EmailError::Invalid))
        );
    }

    /// Order fixed by `register_validates_password_before_username_and_email`.
    #[test]
    fn draft_checks_password_then_username_then_email() {
        assert_eq!(
            draft("ab", "not-an-email", "short").err(),
            Some(AccountCreationError::Password(
                PasswordPolicyError::TooShort
            ))
        );
        assert_eq!(
            draft("ab", "not-an-email", "password123").err(),
            Some(AccountCreationError::Username(UsernameError::Invalid))
        );
        assert_eq!(
            draft("john_doe", "not-an-email", "password123").err(),
            Some(AccountCreationError::Email(EmailError::Invalid))
        );
    }
}
