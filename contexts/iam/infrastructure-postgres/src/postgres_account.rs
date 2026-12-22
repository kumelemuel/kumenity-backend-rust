use crate::sql_fault::{fault, migration_fault};
use iam_application::ports::outbound::{
    account_repository::AccountRepository,
    dtos::account_payloads::{AccountInsertion, AccountSave},
};
use iam_domain::model::account::{
    Account, account_id::AccountId, account_status::AccountStatus, code_validation::CodeValidation,
    email::Email, hashed_password::HashedPassword, username::Username,
};
use kernel::{BoxFuture, Fault};
use sqlx::{
    FromRow, Row,
    postgres::{PgPool, PgPoolOptions, PgRow},
};

/// Nombres de los índices únicos (migración `create_accounts`): su violación
/// es `EmailTaken` o `UsernameTaken`; cualquier otra, `Fault` (PER-3).
const EMAIL_KEY: &str = "accounts_email_key";
const USERNAME_KEY: &str = "accounts_username_key_key";

const REGISTERED: &str = "registered";
const ACTIVE: &str = "active";

const COLUMNS: &str =
    "id, username, username_key, email, password_hash, status, verification_code, version";

/// Adaptador de `AccountRepository` sobre PostgreSQL.
pub struct PostgresAccountAdapter {
    pool: PgPool,
}

impl PostgresAccountAdapter {
    /// Abre el pool y aplica las migraciones pendientes (embebidas en el
    /// binario). Un error aquí es de arranque: lo informa `main`.
    pub async fn connect(url: &str) -> Result<Self, Fault> {
        let pool = PgPoolOptions::new().connect(url).await.map_err(fault)?;
        sqlx::migrate!().run(&pool).await.map_err(migration_fault)?;
        Ok(Self { pool })
    }

    async fn find_where(&self, column: &str, value: &str) -> Result<Option<Account>, Fault> {
        let row: Option<AccountRow> = sqlx::query_as(&format!(
            "SELECT {COLUMNS} FROM accounts WHERE {column} = $1"
        ))
        .bind(value)
        .fetch_optional(&self.pool)
        .await
        .map_err(fault)?;
        row.map(AccountRow::into_account).transpose()
    }

    /// El email y el username guardados de la cuenta, si existe. Las claves
    /// nunca cambian y no hay bajas: lo que se lee aquí es lo que vio el
    /// `UPDATE` anterior.
    async fn stored_keys(&self, id: &AccountId) -> Result<Option<(String, String)>, Fault> {
        sqlx::query_as("SELECT email, username FROM accounts WHERE id = $1")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(fault)
    }
}

/// La fila, privada del adaptador: el modelo de persistencia no sale de aquí.
struct AccountRow {
    id: String,
    username: String,
    username_key: String,
    email: String,
    password_hash: String,
    status: String,
    verification_code: Option<i32>,
    version: i64,
}

impl FromRow<'_, PgRow> for AccountRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            username: row.try_get("username")?,
            username_key: row.try_get("username_key")?,
            email: row.try_get("email")?,
            password_hash: row.try_get("password_hash")?,
            status: row.try_get("status")?,
            verification_code: row.try_get("verification_code")?,
            version: row.try_get("version")?,
        })
    }
}

impl AccountRow {
    /// Reconstituye el agregado (HEX-7). Un dato que ya no pasa su value
    /// object es un dato corrupto: árbol B, sin el valor en el mensaje (ERR-4).
    fn into_account(self) -> Result<Account, Fault> {
        let username = Username::new(self.username)
            .map_err(|_| Fault::new("dato corrupto: username persistido inválido"))?;
        // La clave guardada tiene que ser la que calcula hoy el dominio: si
        // no, las búsquedas y el índice único dejan de verla (PER-3).
        if username.key() != self.username_key {
            return Err(Fault::new(
                "dato corrupto: username_key no coincide con Username::key()",
            ));
        }
        let email = Email::new(self.email)
            .map_err(|_| Fault::new("dato corrupto: email persistido inválido"))?;
        let password = HashedPassword::new(self.password_hash)
            .map_err(|_| Fault::new("dato corrupto: hash persistido inválido"))?;
        let status = match (self.status.as_str(), self.verification_code) {
            (REGISTERED, Some(code)) => AccountStatus::Registered {
                code_validation: u32::try_from(code)
                    .ok()
                    .and_then(|code| CodeValidation::new(code).ok())
                    .ok_or_else(|| Fault::new("dato corrupto: código persistido inválido"))?,
            },
            (ACTIVE, None) => AccountStatus::Active,
            _ => return Err(Fault::new("dato corrupto: estado persistido inválido")),
        };
        let version = u64::try_from(self.version)
            .map_err(|_| Fault::new("dato corrupto: versión persistida negativa"))?;
        Ok(Account::restore(
            AccountId::new(self.id),
            username,
            email,
            password,
            status,
            version,
        ))
    }
}

/// El estado en sus dos columnas: `status` y el código pendiente, si hay.
fn status_columns(status: &AccountStatus) -> (&'static str, Option<i32>) {
    match status {
        AccountStatus::Registered { code_validation } => (
            REGISTERED,
            Some(
                i32::try_from(*code_validation.value())
                    .expect("invariante: un código de 6 dígitos cabe en i32"),
            ),
        ),
        AccountStatus::Active => (ACTIVE, None),
    }
}

/// La versión en su columna `BIGINT`.
fn stored_version(version: u64) -> i64 {
    i64::try_from(version).expect("invariante: una versión cabe en BIGINT")
}

impl AccountRepository for PostgresAccountAdapter {
    fn find_by_username<'a>(
        &'a self,
        username: &'a Username,
    ) -> BoxFuture<'a, Result<Option<Account>, Fault>> {
        Box::pin(async move { self.find_where("username_key", &username.key()).await })
    }

    fn find_by_email<'a>(
        &'a self,
        email: &'a str,
    ) -> BoxFuture<'a, Result<Option<Account>, Fault>> {
        Box::pin(async move { self.find_where("email", email).await })
    }

    fn insert<'a>(
        &'a self,
        account: &'a Account,
    ) -> BoxFuture<'a, Result<AccountInsertion, Fault>> {
        Box::pin(async move {
            let (status, code) = status_columns(account.status());
            let outcome = sqlx::query(
                "INSERT INTO accounts \
                 (id, username, username_key, email, password_hash, status, verification_code, \
                 version) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            )
            .bind(account.id().as_str())
            .bind(account.username().value())
            .bind(account.username().key())
            .bind(account.email().value())
            .bind(account.password().value())
            .bind(status)
            .bind(code)
            .bind(stored_version(account.version()))
            .execute(&self.pool)
            .await;
            match outcome {
                Ok(_) => Ok(AccountInsertion::Inserted),
                // Un índice único respondió: éxito del puerto (ERR-3).
                Err(sqlx::Error::Database(error)) if error.constraint() == Some(EMAIL_KEY) => {
                    Ok(AccountInsertion::EmailTaken)
                }
                Err(sqlx::Error::Database(error)) if error.constraint() == Some(USERNAME_KEY) => {
                    Ok(AccountInsertion::UsernameTaken)
                }
                // La clave primaria (un id repetido) o cualquier otra falla.
                Err(error) => Err(fault(error)),
            }
        })
    }

    /// Actualiza la cuenta con el mismo id, email, username y versión, y sube
    /// la versión en 1, en un solo `UPDATE`: dos `save` de la misma versión
    /// no pueden ganar los dos (D26). Si no cambió ninguna fila, la fila dice
    /// por qué: sin fila, un id desconocido (`Fault`); con otro email o
    /// username, una clave inmutable cambiada (`Fault`); si no, otra versión
    /// (`Stale`), porque la versión solo sube.
    fn save<'a>(&'a self, account: &'a Account) -> BoxFuture<'a, Result<AccountSave, Fault>> {
        Box::pin(async move {
            let (status, code) = status_columns(account.status());
            let updated = sqlx::query(
                "UPDATE accounts SET password_hash = $2, status = $3, verification_code = $4, \
                 version = version + 1 \
                 WHERE id = $1 AND email = $5 AND username = $6 AND version = $7",
            )
            .bind(account.id().as_str())
            .bind(account.password().value())
            .bind(status)
            .bind(code)
            .bind(account.email().value())
            .bind(account.username().value())
            .bind(stored_version(account.version()))
            .execute(&self.pool)
            .await
            .map_err(fault)?
            .rows_affected();
            if updated > 0 {
                return Ok(AccountSave::Saved);
            }
            match self.stored_keys(account.id()).await? {
                None => Err(Fault::new("save de una cuenta que no existe")),
                Some((email, username))
                    if email != *account.email().value()
                        || username != *account.username().value() =>
                {
                    Err(Fault::new("save cambia una clave única de una cuenta"))
                }
                Some(_) => Ok(AccountSave::Stale),
            }
        })
    }
}
