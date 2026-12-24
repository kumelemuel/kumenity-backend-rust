use iam_domain::{errors::UsernameError, model::account::username::Username};

pub struct AuthenticateAccountCommand {
    pub username: String,
    pub password: String,
}

impl AuthenticateAccountCommand {
    /// The username as the lookup compares it (D10, D13 b):
    /// `Username::key()`, so another casing of the same username is the same
    /// key. A username that is not valid names no account; its key is the
    /// trimmed text in lowercase. The limit by identifier of `authenticate`
    /// (D31) counts by it.
    pub fn lookup_key(&self) -> String {
        match Username::new(self.username.clone()) {
            Ok(username) => username.key(),
            Err(UsernameError::Invalid) => self.username.trim().to_lowercase(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(username: &str) -> AuthenticateAccountCommand {
        AuthenticateAccountCommand {
            username: username.to_string(),
            password: "s3cret-password".to_string(),
        }
    }

    #[test]
    fn the_lookup_key_of_a_username_is_its_canonical_key() {
        assert_eq!(command("  Ana_Doe ").lookup_key(), "ana_doe");
        assert_eq!(
            command("ANA_DOE").lookup_key(),
            command("ana_doe").lookup_key()
        );
    }

    #[test]
    fn the_lookup_key_of_an_invalid_username_is_the_trimmed_text_in_lowercase() {
        assert_eq!(command("  AB ").lookup_key(), "ab");
        assert_eq!(command(" Ana Doe ").lookup_key(), "ana doe");
        assert_eq!(command(&"X".repeat(33)).lookup_key(), "x".repeat(33));
    }
}
