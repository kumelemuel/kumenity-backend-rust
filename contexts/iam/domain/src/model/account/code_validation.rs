use super::super::super::errors::CodeValidationError;
use kernel::ValueObject;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CodeValidation(u32);

const MIN: u32 = 100_000;
const MAX: u32 = 999_999;

impl ValueObject for CodeValidation {}

impl CodeValidation {
    pub fn new(value: u32) -> Result<Self, CodeValidationError> {
        if (MIN..=MAX).contains(&value) {
            Ok(Self(value))
        } else {
            Err(CodeValidationError::Invalid)
        }
    }

    pub fn value(&self) -> &u32 {
        &self.0
    }
}

/// Sin el código: un `Debug` de `Account` termina en un log o en el mensaje de
/// un `assert` (ERR-4).
impl fmt::Debug for CodeValidation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("CodeValidation(<oculto>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn debug_does_not_print_the_code() {
        let code = CodeValidation::new(654_321).expect("invariante: código de prueba válido");

        assert!(!format!("{code:?}").contains("654321"));
    }

    #[test]
    fn accepts_six_digits_value() {
        assert!(CodeValidation::new(100_000).is_ok());
        assert!(CodeValidation::new(999_999).is_ok());
    }

    #[test]
    fn rejects_out_of_bounds() {
        assert_eq!(
            CodeValidation::new(99_999),
            Err(CodeValidationError::Invalid)
        );
        assert_eq!(
            CodeValidation::new(1_000_000),
            Err(CodeValidationError::Invalid)
        );
    }
}
