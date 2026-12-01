use crate::domain::model::account::code_validation::CodeValidation;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountStatus {
    Registered { code_validation: CodeValidation },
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
    use super::*;

    #[test]
    fn only_active_user_can_authenticate() {
        let code_validation = CodeValidation::new(123_123).expect("invariante: código válido");
        assert!(AccountStatus::Active.can_authenticate());
        assert!(!AccountStatus::Registered { code_validation }.can_authenticate());
    }
}
