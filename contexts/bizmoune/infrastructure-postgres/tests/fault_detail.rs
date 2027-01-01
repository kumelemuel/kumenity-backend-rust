//! El `Fault` de una violación que el adaptador no traduce lleva el SQLSTATE, la
//! restricción y la tabla, y ningún valor de la fila (ERR-4). Postgres pone la
//! fila en el `DETAIL` («Key (id)=(…)», «Failing row contains (…)»), y el
//! `Debug` de `sqlx::Error` lo imprime: ahí irían el hash y el digest del
//! código de verificación. Necesita la base de `TEST_DATABASE_URL`, como la batería.

mod common;

use bizmoune_application::ports::outbound::account_repository::AccountRepository;
use bizmoune_domain::model::account::{
    Account, account_id::AccountId, account_status::AccountStatus, code_digest::CodeDigest,
    email::Email, hashed_password::HashedPassword, pending_code::PendingCode, username::Username,
};
use bizmoune_infrastructure_postgres::PostgresAccountAdapter;
use common::{fresh_database, on_runtime};
use kernel::Fault;
use sqlx::{Connection, PgConnection};
use std::{error::Error, time::SystemTime};

const ID: &str = "id-fila-secreta";
const USERNAME: &str = "usuario_secreto";
const EMAIL: &str = "secreto@example.com";
const HASH: &str = "$argon2id$v=19$m=65536,t=2,p=1$hash-secreto-hash-secreto-hash-secreto";
/// El byte de los digests de prueba.
const DIGEST_BYTE: u8 = 0x5a;
/// El byte del digest que la restricción de prueba rechaza.
const REJECTED_BYTE: u8 = 0xc3;

/// El digest de 32 bytes iguales a `byte`, en el hexadecimal de Postgres.
fn digest_hex(byte: u8) -> String {
    format!("{byte:02x}").repeat(CodeDigest::LEN)
}

fn account(id: &str, username: &str, email: &str, digest_byte: u8) -> Account {
    Account::restore(
        AccountId::new(id.to_string()),
        Username::new(username.to_string()).expect("invariante: username de prueba válido"),
        Email::new(email.to_string()).expect("invariante: email de prueba válido"),
        HashedPassword::new(HASH.to_string()).expect("invariante: hash de prueba válido"),
        AccountStatus::Registered {
            pending: PendingCode::issue(
                CodeDigest::new([digest_byte; CodeDigest::LEN]),
                SystemTime::now(),
            ),
        },
        0,
    )
}

/// El adaptador sobre una base nueva, y una conexión directa a la misma base.
async fn adapter_and_connection() -> (PostgresAccountAdapter, PgConnection) {
    let url = fresh_database().await;
    let adapter = PostgresAccountAdapter::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra");
    let connection = PgConnection::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones");
    (adapter, connection)
}

/// Una restricción que la migración no tiene: la única forma de que una fila
/// que pasa el dominio viole un `CHECK`.
async fn reject_the_code(connection: &mut PgConnection) {
    sqlx::query(&format!(
        "ALTER TABLE accounts ADD CONSTRAINT test_rejects_code \
         CHECK (code_digest <> decode('{}', 'hex'))",
        digest_hex(REJECTED_BYTE)
    ))
    .execute(connection)
    .await
    .expect("invariante: la restricción de prueba se agrega");
}

/// Ni el `Display` ni el `Debug` del `Fault`, ni los de ningún eslabón de su
/// cadena de causas (la que imprime el `FaultReporter`), llevan alguno de
/// `values`. Sí llevan el SQLSTATE, la restricción y la tabla.
fn assert_hides(fault: &Fault, values: &[&str], sqlstate: &str, constraint: &str) {
    let mut texts = vec![fault.to_string(), format!("{fault:?}")];
    let mut link: Option<&(dyn Error + 'static)> = Some(fault.detail());
    while let Some(error) = link {
        texts.push(error.to_string());
        texts.push(format!("{error:?}"));
        link = error.source();
    }
    for text in &texts {
        for value in values {
            assert!(!text.contains(value), "el Fault lleva «{value}»: {text}");
        }
    }
    let detail = fault.detail().to_string();
    for expected in [
        format!("SQLSTATE {sqlstate}"),
        format!("restricción {constraint}"),
        "tabla accounts".to_string(),
    ] {
        assert!(detail.contains(&expected), "falta «{expected}»: {detail}");
    }
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn an_untranslated_unique_violation_is_a_fault_without_the_row() {
    on_runtime(async {
        let (adapter, _connection) = adapter_and_connection().await;
        adapter
            .insert(&account(ID, "ana", "ana@example.com", DIGEST_BYTE))
            .await
            .expect("invariante: la primera alta entra");

        // El mismo id con otras claves únicas: viola la clave primaria, que
        // no es una respuesta del puerto.
        let fault = adapter
            .insert(&account(ID, USERNAME, EMAIL, DIGEST_BYTE))
            .await
            .expect_err("un id repetido es Fault");

        assert_hides(
            &fault,
            &[ID, USERNAME, EMAIL, HASH],
            "23505",
            "accounts_pkey",
        );
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_check_violation_on_insert_is_a_fault_without_the_row() {
    on_runtime(async {
        let (adapter, mut connection) = adapter_and_connection().await;
        reject_the_code(&mut connection).await;

        let fault = adapter
            .insert(&account(ID, USERNAME, EMAIL, REJECTED_BYTE))
            .await
            .expect_err("una fila que viola un CHECK es Fault");

        assert_hides(
            &fault,
            &[ID, USERNAME, EMAIL, HASH, &digest_hex(REJECTED_BYTE)[..16]],
            "23514",
            "test_rejects_code",
        );
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_check_violation_on_save_is_a_fault_without_the_row() {
    on_runtime(async {
        let (adapter, mut connection) = adapter_and_connection().await;
        adapter
            .insert(&account(ID, USERNAME, EMAIL, DIGEST_BYTE))
            .await
            .expect("invariante: el alta entra");
        reject_the_code(&mut connection).await;

        let fault = adapter
            .save(&account(ID, USERNAME, EMAIL, REJECTED_BYTE))
            .await
            .expect_err("una fila que viola un CHECK es Fault");

        assert_hides(
            &fault,
            &[ID, USERNAME, EMAIL, HASH, &digest_hex(REJECTED_BYTE)[..16]],
            "23514",
            "test_rejects_code",
        );
    });
}
