use super::super::super::errors::hashed_password::HashedPasswordError;
use kernel::ValueObject;
use std::fmt;

#[derive(Clone, PartialEq, Eq)]
pub struct HashedPassword(String);

impl ValueObject for HashedPassword {}

impl HashedPassword {
    pub fn new(value: String) -> Result<Self, HashedPasswordError> {
        if value.trim().is_empty() {
            return Err(HashedPasswordError::Invalid);
        }

        if !Self::looks_like_a_hash(&value) {
            return Err(HashedPasswordError::Invalid);
        }

        Ok(Self(value))
    }

    pub fn value(&self) -> &String {
        &self.0
    }
}

impl HashedPassword {
    fn looks_like_a_hash(value: &str) -> bool {
        value.len() >= 50
    }
}

/// Sin el hash: un `Debug` de `Account` termina en un log o en el mensaje de
/// un `assert` (ERR-4).
impl fmt::Debug for HashedPassword {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HashedPassword(<oculto>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_does_not_print_the_hash() {
        let hash = HashedPassword::new(format!("$argon2id$secreto{}", "x".repeat(50)))
            .expect("invariante: hash de prueba válido");

        assert!(!format!("{hash:?}").contains("secreto"));
    }

    #[test]
    fn creates_valid_hashed_password() {
        let hash = HashedPassword::new(String::from(
            "$argon2id$v=19$m=65536,t=2,p=1$hashhashhashhashhashhashhashhashhash",
        ));

        assert!(hash.is_ok());
    }

    #[test]
    fn rejects_empty_hash() {
        let result = HashedPassword::new(String::from(""));
        assert_eq!(result, Err(HashedPasswordError::Invalid));
    }

    #[test]
    fn rejects_whitespace_hash() {
        let result = HashedPassword::new(String::from("   "));
        assert_eq!(result, Err(HashedPasswordError::Invalid));
    }

    #[test]
    fn rejects_too_short_hash() {
        let result = HashedPassword::new(String::from("short"));
        assert_eq!(result, Err(HashedPasswordError::Invalid));
    }

    #[test]
    fn equal_hashes_are_equal() {
        let h1 = HashedPassword::new("x".repeat(60)).unwrap();
        let h2 = HashedPassword::new("x".repeat(60)).unwrap();

        assert_eq!(h1, h2);
    }
}
