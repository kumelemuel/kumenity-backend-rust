use crate::sql_fault::{fault, migration_fault};
use bizmoune_application::ports::outbound::{
    account_repository::AccountRepository,
    dtos::account_payloads::{AccountInsertion, AccountSave},
};
use bizmoune_domain::model::account::{
    Account, account_id::AccountId, account_status::AccountStatus, code_digest::CodeDigest,
    email::Email, hashed_password::HashedPassword, pending_code::PendingCode, username::Username,
};
use kernel::{BoxFuture, Fault};
use sqlx::{
    FromRow, Row,
    postgres::{PgPool, PgPoolOptions, PgRow},
};
use std::time::{Duration, UNIX_EPOCH};
use time::OffsetDateTime;

/// Nombres de los índices únicos (migración `create_accounts`): su violación
/// es `EmailTaken` o `UsernameTaken`; cualquier otra, `Fault` (PER-3).
const EMAIL_KEY: &str = "accounts_email_key";
const USERNAME_KEY: &str = "accounts_username_key_key";

const REGISTERED: &str = "registered";
const ACTIVE: &str = "active";

/// `code_issued_at` se lee en microsegundos desde 1970, no como
/// `OffsetDateTime`: el decode de sqlx entra en pánico con un instante que
/// `time` no representa. `infinity` falla en el `CAST` (un `Fault`).
const COLUMNS: &str = "id, username, username_key, email, password_hash, status, code_digest, \
                       (EXTRACT(EPOCH FROM code_issued_at) * 1000000)::BIGINT \
                       AS code_issued_at_micros, code_failed_attempts, version";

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
    code_digest: Option<Vec<u8>>,
    code_issued_at_micros: Option<i64>,
    code_failed_attempts: Option<i16>,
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
            code_digest: row.try_get("code_digest")?,
            code_issued_at_micros: row.try_get("code_issued_at_micros")?,
            code_failed_attempts: row.try_get("code_failed_attempts")?,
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
        let status = match (
            self.status.as_str(),
            self.code_digest,
            self.code_issued_at_micros,
            self.code_failed_attempts,
        ) {
            (REGISTERED, Some(digest), Some(issued_at), Some(failed_attempts)) => {
                AccountStatus::Registered {
                    pending: pending_code(digest, issued_at, failed_attempts)?,
                }
            }
            (ACTIVE, None, None, None) => AccountStatus::Active,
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

/// El código pendiente desde sus tres columnas. Un digest de otro largo o
/// unos intentos negativos son un dato corrupto, sin el valor en el mensaje
/// (ERR-4): el digest no sale del adaptador.
fn pending_code(
    digest: Vec<u8>,
    issued_at_micros: i64,
    failed_attempts: i16,
) -> Result<PendingCode, Fault> {
    let digest: [u8; CodeDigest::LEN] = digest
        .try_into()
        .map_err(|_| Fault::new("dato corrupto: digest del código persistido de otro largo"))?;
    let failed_attempts = u8::try_from(failed_attempts)
        .map_err(|_| Fault::new("dato corrupto: intentos fallidos persistidos inválidos"))?;
    let since_epoch = Duration::from_micros(issued_at_micros.unsigned_abs());
    let issued_at = if issued_at_micros >= 0 {
        UNIX_EPOCH.checked_add(since_epoch)
    } else {
        UNIX_EPOCH.checked_sub(since_epoch)
    }
    .ok_or_else(|| Fault::new("dato corrupto: emisión del código persistida fuera de rango"))?;
    Ok(PendingCode::restore(
        CodeDigest::new(digest),
        issued_at,
        failed_attempts,
    ))
}

/// El código pendiente en sus columnas: digest, emisión e intentos.
struct PendingColumns {
    digest: Vec<u8>,
    issued_at: OffsetDateTime,
    failed_attempts: i16,
}

/// El estado en sus columnas: `status` y el código pendiente, si hay.
fn status_columns(status: &AccountStatus) -> (&'static str, Option<PendingColumns>) {
    match status {
        AccountStatus::Registered { pending } => (
            REGISTERED,
            Some(PendingColumns {
                digest: pending.digest().as_bytes().to_vec(),
                issued_at: OffsetDateTime::from(pending.issued_at()),
                failed_attempts: i16::from(pending.failed_attempts()),
            }),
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
            let (status, pending) = status_columns(account.status());
            let pending = pending.as_ref();
            let outcome = sqlx::query(
                "INSERT INTO accounts \
                 (id, username, username_key, email, password_hash, status, code_digest, \
                 code_issued_at, code_failed_attempts, version) \
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
            )
            .bind(account.id().as_str())
            .bind(account.username().value())
            .bind(account.username().key())
            .bind(account.email().value())
            .bind(account.password().value())
            .bind(status)
            .bind(pending.map(|p| p.digest.as_slice()))
            .bind(pending.map(|p| p.issued_at))
            .bind(pending.map(|p| p.failed_attempts))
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
            let (status, pending) = status_columns(account.status());
            let pending = pending.as_ref();
            let updated = sqlx::query(
                "UPDATE accounts SET password_hash = $2, status = $3, code_digest = $4, \
                 code_issued_at = $5, code_failed_attempts = $6, version = version + 1 \
                 WHERE id = $1 AND email = $7 AND username = $8 AND version = $9",
            )
            .bind(account.id().as_str())
            .bind(account.password().value())
            .bind(status)
            .bind(pending.map(|p| p.digest.as_slice()))
            .bind(pending.map(|p| p.issued_at))
            .bind(pending.map(|p| p.failed_attempts))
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
