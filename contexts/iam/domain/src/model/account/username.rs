use super::super::super::errors::username::UsernameError;
use kernel::ValueObject;

/// A username as it was written (trimmed). Two usernames are the same
/// username when their `key()` matches (D13 b): `==` and `Hash` compare the
/// written form, so neither decides uniqueness or lookup.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Username(String);

impl ValueObject for Username {}

impl Username {
    pub fn new(value: String) -> Result<Self, UsernameError> {
        let trimmed = value.trim();

        if trimmed.is_empty() {
            return Err(UsernameError::Invalid);
        }

        let length = trimmed.chars().count();
        if !(3..=32).contains(&length) {
            return Err(UsernameError::Invalid);
        }

        if trimmed.contains(' ') {
            return Err(UsernameError::Invalid);
        }

        Ok(Self(trimmed.to_string()))
    }

    pub fn value(&self) -> &String {
        &self.0
    }

    /// Canonical key for uniqueness and lookup: the trimmed value in lowercase
    /// (D13 b). `value` keeps the casing as it was written.
    pub fn key(&self) -> String {
        self.0.to_lowercase()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_valid_username() {
        let username = Username::new("john_doe".to_string());

        assert!(username.is_ok());
        assert_eq!(username.unwrap().value(), "john_doe");
    }

    #[test]
    fn trims_whitespace() {
        let username = Username::new("  alice  ".to_string()).unwrap();

        assert_eq!(username.value(), "alice");
    }

    #[test]
    fn rejects_empty_username() {
        let result = Username::new("   ".to_string());

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn rejects_too_short_username() {
        let result = Username::new("ab".to_string());

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn rejects_too_long_username() {
        let value = "a".repeat(33);
        let result = Username::new(value);

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn rejects_username_of_2_multibyte_characters() {
        // 2 characters, 3 bytes: the minimum counts characters.
        let result = Username::new("ñu".to_string());

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn accepts_username_of_32_accented_characters() {
        // 32 characters, 64 bytes: the limit counts characters.
        let value = "é".repeat(32);

        let username = Username::new(value.clone());

        assert_eq!(username.map(|u| u.value().clone()), Ok(value));
    }

    #[test]
    fn rejects_username_with_spaces() {
        let result = Username::new("john doe".to_string());

        assert_eq!(result, Err(UsernameError::Invalid));
    }

    #[test]
    fn usernames_that_differ_only_in_casing_have_the_same_key() {
        let written = Username::new("Ana".to_string()).unwrap();
        let shouted = Username::new(" ANA ".to_string()).unwrap();

        assert_eq!(written.key(), "ana");
        assert_eq!(shouted.key(), written.key());
    }

    #[test]
    fn username_keeps_its_registered_casing() {
        let username = Username::new(" Ana ".to_string()).unwrap();

        assert_eq!(username.value(), "Ana");
    }

    #[test]
    fn usernames_with_same_value_are_equal() {
        let u1 = Username::new("bob".to_string()).unwrap();
        let u2 = Username::new("bob".to_string()).unwrap();

        assert_eq!(u1, u2);
    }
}
