use crate::sql_fault::{fault, migration_fault};
use bizmoune_application::ports::outbound::{
    account_outbox_repository::AccountOutboxRepository,
    account_repository::AccountRepository,
    dtos::{
        account_outbox_payloads::{
            AccountOutboxClaim, AccountOutboxEntry, UnreadableAccountOutboxEntry,
        },
        account_payloads::{AccountInsertion, AccountSave},
    },
};
use bizmoune_domain::{
    events::{AccountEvent, VerificationCodeIssued},
    model::account::{
        Account, account_id::AccountId, account_status::AccountStatus, code_digest::CodeDigest,
        email::Email, hashed_password::HashedPassword, pending_code::PendingCode,
        sealed_code::SealedCode, username::Username,
    },
};
use kernel::{BoxFuture, Fault};
use sqlx::{
    FromRow, PgConnection, Row,
    postgres::{PgPool, PgPoolOptions, PgRow},
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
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

/// `kind` de `VerificationCodeIssued` en `account_outbox`.
const VERIFICATION_CODE_ISSUED: &str = "verification_code_issued";

/// Adaptador de `AccountRepository` sobre PostgreSQL. Cada alta y cada
/// `save` escriben la cuenta y sus eventos pendientes en `account_outbox` en
/// la misma transacción (D48): se guardan juntos o no se guarda ninguno.
pub struct PostgresAccountAdapter {
    pool: PgPool,
}

/// Adaptador de `AccountOutboxRepository` sobre PostgreSQL (D48): la tabla
/// `account_outbox` de la misma base, con el pool de su
/// `PostgresAccountAdapter` (`outbox()`).
pub struct PostgresAccountOutboxAdapter {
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

    /// El outbox de estas cuentas, con el mismo pool.
    pub fn outbox(&self) -> PostgresAccountOutboxAdapter {
        PostgresAccountOutboxAdapter {
            pool: self.pool.clone(),
        }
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

/// Escribe en `account_outbox` los eventos pendientes de `account`, en
/// `connection` (la transacción de la cuenta, D48).
async fn record_events(connection: &mut PgConnection, account: &Account) -> Result<(), Fault> {
    for event in account.pending_events() {
        match event {
            AccountEvent::VerificationCodeIssued(issued) => {
                sqlx::query(
                    "INSERT INTO account_outbox (account_id, kind, email, sealed_code, issued_at) \
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(issued.account_id.as_str())
                .bind(VERIFICATION_CODE_ISSUED)
                .bind(issued.email.value())
                .bind(issued.sealed_code.as_bytes())
                .bind(OffsetDateTime::from(issued.issued_at))
                .execute(&mut *connection)
                .await
                .map_err(fault)?;
            }
        }
    }
    Ok(())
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

    /// La cuenta y sus eventos, en una transacción (D48): si un índice único
    /// responde, la transacción se descarta sin guardar nada.
    fn insert<'a>(
        &'a self,
        account: &'a Account,
    ) -> BoxFuture<'a, Result<AccountInsertion, Fault>> {
        Box::pin(async move {
            let mut transaction = self.pool.begin().await.map_err(fault)?;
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
            .execute(&mut *transaction)
            .await;
            match outcome {
                Ok(_) => {
                    record_events(&mut transaction, account).await?;
                    transaction.commit().await.map_err(fault)?;
                    Ok(AccountInsertion::Inserted)
                }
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
    /// (`Stale`), porque la versión solo sube. Con sus eventos, en la misma
    /// transacción (D48): sin fila cambiada, no se escribe ninguno.
    fn save<'a>(&'a self, account: &'a Account) -> BoxFuture<'a, Result<AccountSave, Fault>> {
        Box::pin(async move {
            let mut transaction = self.pool.begin().await.map_err(fault)?;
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
            .execute(&mut *transaction)
            .await
            .map_err(fault)?
            .rows_affected();
            if updated > 0 {
                record_events(&mut transaction, account).await?;
                transaction.commit().await.map_err(fault)?;
                return Ok(AccountSave::Saved);
            }
            drop(transaction);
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

/// Un evento del outbox, como lo devuelve `claim_due`.
const OUTBOX_COLUMNS: &str = "id, account_id, kind, email, sealed_code, \
                              (EXTRACT(EPOCH FROM issued_at) * 1000000)::BIGINT \
                              AS issued_at_micros, attempts";

/// La fila del outbox, privada del adaptador.
struct OutboxRow {
    id: i64,
    account_id: String,
    kind: String,
    email: String,
    sealed_code: Option<Vec<u8>>,
    issued_at_micros: i64,
    attempts: i32,
}

impl FromRow<'_, PgRow> for OutboxRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            account_id: row.try_get("account_id")?,
            kind: row.try_get("kind")?,
            email: row.try_get("email")?,
            sealed_code: row.try_get("sealed_code")?,
            issued_at_micros: row.try_get("issued_at_micros")?,
            attempts: row.try_get("attempts")?,
        })
    }
}

impl OutboxRow {
    /// Reconstituye el evento. Un dato que ya no pasa sus value objects es
    /// corrupto: árbol B, sin el valor en el mensaje (ERR-4).
    fn into_entry(self) -> Result<AccountOutboxEntry, Fault> {
        let id = u64::try_from(self.id)
            .map_err(|_| Fault::new("dato corrupto: id de outbox negativo"))?;
        let attempts = u32::try_from(self.attempts)
            .map_err(|_| Fault::new("dato corrupto: intentos de outbox negativos"))?;
        if self.kind != VERIFICATION_CODE_ISSUED {
            return Err(Fault::new("dato corrupto: tipo de evento desconocido"));
        }
        let email = Email::new(self.email)
            .map_err(|_| Fault::new("dato corrupto: email de outbox inválido"))?;
        let sealed_code = self
            .sealed_code
            .ok_or_else(|| Fault::new("dato corrupto: evento pendiente sin código sellado"))?;
        let since_epoch = Duration::from_micros(self.issued_at_micros.unsigned_abs());
        let issued_at = if self.issued_at_micros >= 0 {
            UNIX_EPOCH.checked_add(since_epoch)
        } else {
            UNIX_EPOCH.checked_sub(since_epoch)
        }
        .ok_or_else(|| Fault::new("dato corrupto: emisión de outbox fuera de rango"))?;
        Ok(AccountOutboxEntry {
            id,
            event: AccountEvent::VerificationCodeIssued(VerificationCodeIssued {
                account_id: AccountId::new(self.account_id),
                email,
                sealed_code: SealedCode::new(sealed_code),
                issued_at,
            }),
            attempts,
        })
    }
}

/// El id en su columna `BIGINT`: uno que no cabe no existe.
fn outbox_id(id: u64) -> Result<i64, Fault> {
    i64::try_from(id).map_err(|_| Fault::new("id de outbox fuera de rango"))
}

/// Lo pendiente: ni procesado ni apartado.
const PENDING: &str = "processed_at IS NULL AND set_aside_at IS NULL";

/// Los tipos de evento que esta versión sabe leer: `claim_due` solo toma
/// esos. Uno desconocido lo escribió una versión más nueva (un despliegue
/// escalonado): se deja para ella, sin apartarlo ni borrar su secreto.
const KNOWN_KINDS: &str = "kind IN ('verification_code_issued')";

/// Una fila que `claim_due` tomó: el evento, o por qué no se lee, sin el
/// dato (ERR-4). Solo es ilegible lo que no pasa sus value objects: un
/// error al decodificar la fila es del esquema (el código y la migración no
/// coinciden), valdría para todas, y es `Fault` de todo el `claim_due`.
fn claimed(row: &PgRow) -> Result<Result<AccountOutboxEntry, UnreadableAccountOutboxEntry>, Fault> {
    let row = OutboxRow::from_row(row).map_err(fault)?;
    let id =
        u64::try_from(row.id).map_err(|_| Fault::new("dato corrupto: id de outbox negativo"))?;
    Ok(row
        .into_entry()
        .map_err(|cause| UnreadableAccountOutboxEntry {
            id,
            cause: cause.detail().to_string(),
        }))
}

impl PostgresAccountOutboxAdapter {
    /// Después de un `UPDATE` que no tocó ninguna fila pendiente: `Ok` si el
    /// evento existe y ya se procesó o se apartó (otra instancia se
    /// adelantó, contrato), `Fault` si el id no existe.
    async fn already_settled(&self, id: u64, operation: &str) -> Result<(), Fault> {
        let settled: Option<bool> = sqlx::query_scalar(&format!(
            "SELECT NOT ({PENDING}) FROM account_outbox WHERE id = $1"
        ))
        .bind(outbox_id(id)?)
        .fetch_optional(&self.pool)
        .await
        .map_err(fault)?;
        match settled {
            Some(true) => Ok(()),
            _ => Err(Fault::new(format!(
                "{operation} de un id de outbox desconocido"
            ))),
        }
    }
}

impl AccountOutboxRepository for PostgresAccountOutboxAdapter {
    /// Toma y corre el turno en un solo `UPDATE`, con `FOR UPDATE SKIP
    /// LOCKED`: dos despachadores a la vez no toman el mismo evento. Cada
    /// fila se reconstituye por su cuenta: una corrupta vuelve en
    /// `unreadable` y no hace fallar a las demás.
    fn claim_due<'a>(
        &'a self,
        now: SystemTime,
        lease_until: SystemTime,
        limit: usize,
    ) -> BoxFuture<'a, Result<AccountOutboxClaim, Fault>> {
        Box::pin(async move {
            let limit = i64::try_from(limit).unwrap_or(i64::MAX);
            let rows: Vec<PgRow> = sqlx::query(&format!(
                "UPDATE account_outbox SET due_at = $2 \
                 WHERE id IN (SELECT id FROM account_outbox \
                 WHERE {PENDING} AND {KNOWN_KINDS} AND (due_at IS NULL OR due_at <= $1) \
                 ORDER BY id LIMIT $3 FOR UPDATE SKIP LOCKED) \
                 RETURNING {OUTBOX_COLUMNS}"
            ))
            .bind(OffsetDateTime::from(now))
            .bind(OffsetDateTime::from(lease_until))
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(fault)?;
            let mut claim = AccountOutboxClaim::default();
            for row in &rows {
                match claimed(row)? {
                    Ok(entry) => claim.entries.push(entry),
                    Err(unreadable) => claim.unreadable.push(unreadable),
                }
            }
            claim.entries.sort_by_key(|entry| entry.id);
            claim.unreadable.sort_by_key(|unreadable| unreadable.id);
            Ok(claim)
        })
    }

    /// Marca el evento y borra su código sellado (D48). Uno ya procesado o
    /// apartado queda como está (contrato).
    fn mark_processed<'a>(&'a self, id: u64, at: SystemTime) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            let updated = sqlx::query(&format!(
                "UPDATE account_outbox SET processed_at = $2, sealed_code = NULL \
                 WHERE id = $1 AND {PENDING}"
            ))
            .bind(outbox_id(id)?)
            .bind(OffsetDateTime::from(at))
            .execute(&self.pool)
            .await
            .map_err(fault)?
            .rows_affected();
            if updated == 0 {
                return self.already_settled(id, "mark_processed").await;
            }
            Ok(())
        })
    }

    fn schedule_retry<'a>(
        &'a self,
        id: u64,
        attempts: u32,
        retry_at: SystemTime,
    ) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            let attempts = i32::try_from(attempts).unwrap_or(i32::MAX);
            let updated = sqlx::query(&format!(
                "UPDATE account_outbox SET attempts = $2, due_at = $3 \
                 WHERE id = $1 AND {PENDING}"
            ))
            .bind(outbox_id(id)?)
            .bind(attempts)
            .bind(OffsetDateTime::from(retry_at))
            .execute(&self.pool)
            .await
            .map_err(fault)?
            .rows_affected();
            if updated == 0 {
                return self.already_settled(id, "schedule_retry").await;
            }
            Ok(())
        })
    }

    /// Aparta el evento con su causa y borra su código sellado. Uno ya
    /// procesado o apartado queda como está (contrato).
    fn set_aside<'a>(
        &'a self,
        id: u64,
        cause: &'a str,
        at: SystemTime,
    ) -> BoxFuture<'a, Result<(), Fault>> {
        Box::pin(async move {
            let updated = sqlx::query(&format!(
                "UPDATE account_outbox \
                 SET set_aside_at = $2, set_aside_cause = $3, sealed_code = NULL \
                 WHERE id = $1 AND {PENDING}"
            ))
            .bind(outbox_id(id)?)
            .bind(OffsetDateTime::from(at))
            .bind(cause)
            .execute(&self.pool)
            .await
            .map_err(fault)?
            .rows_affected();
            if updated == 0 {
                return self.already_settled(id, "set_aside").await;
            }
            Ok(())
        })
    }

    fn purge_processed<'a>(&'a self, before: SystemTime) -> BoxFuture<'a, Result<u64, Fault>> {
        Box::pin(async move {
            // Un solo `DELETE`: con la purga cada hora, cada uno borra una
            // hora de eventos (D49 anota cuándo pasar a lotes).
            Ok(
                sqlx::query("DELETE FROM account_outbox WHERE processed_at < $1")
                    .bind(OffsetDateTime::from(before))
                    .execute(&self.pool)
                    .await
                    .map_err(fault)?
                    .rows_affected(),
            )
        })
    }
}
