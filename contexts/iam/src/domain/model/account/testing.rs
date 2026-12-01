//! Cuentas de prueba del dominio: código de primera clase, como
//! `application::testing`. Disponibles para los tests de este crate y, con la
//! feature `testing`, para los de otros crates.

use crate::domain::model::account::{
    Account, account_factory::AccountFactory, account_id::AccountId, account_status::AccountStatus,
    code_validation::CodeValidation, email::Email, hashed_password::HashedPassword,
    username::Username,
};

const DUMMY_HASH: &str =
    "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

impl AccountFactory {
    /// Pending verification with the code 123123.
    pub fn dummy_account() -> Account {
        Self::account("john_doe", "john@example.com", Self::pending(123_123))
    }

    pub fn dummy_account_with_status(status: AccountStatus) -> Account {
        Self::account("dummy", "dummy@example.com", status)
    }

    /// `Registered`, waiting for `code`.
    pub fn pending(code: u32) -> AccountStatus {
        AccountStatus::Registered {
            code_validation: CodeValidation::new(code)
                .expect("invariante: código de prueba válido"),
        }
    }

    fn account(username: &str, email: &str, status: AccountStatus) -> Account {
        Account::restore(
            AccountId::new(format!("id-{username}")),
            Username::new(username.to_string()).expect("invariante: username de prueba válido"),
            Email::new(email.to_string()).expect("invariante: email de prueba válido"),
            HashedPassword::new(DUMMY_HASH.to_string()).expect("invariante: hash de prueba válido"),
            status,
        )
    }
}
