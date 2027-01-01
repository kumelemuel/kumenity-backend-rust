//! Lo propio de Postgres que la batería de contrato no cubre: una fila que ya
//! no pasa sus value objects (una migración o una edición a mano la dejó así)
//! es un dato corrupto. Las búsquedas responden `Fault`, sin el valor en el
//! detalle (ERR-4). Hay un caso por columna que se reconstituye, más la
//! `username_key` desalineada. Necesita la base de `TEST_DATABASE_URL`, como
//! la batería.

mod common;

use bizmoune_application::ports::outbound::account_repository::AccountRepository;
use bizmoune_infrastructure_postgres::PostgresAccountAdapter;
use common::{fresh_database, on_runtime};
use sqlx::{Connection, PgConnection};

const HASH: &str =
    "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

/// Una fila escrita a mano, saltando al adaptador. Por defecto, válida.
struct Row {
    username: &'static str,
    username_key: &'static str,
    email: &'static str,
    password_hash: &'static str,
    /// El digest del código pendiente, en hexadecimal.
    digest_hex: &'static str,
}

/// 32 bytes: el largo de un HMAC-SHA256.
const DIGEST_HEX: &str = "a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8f90";

const VALID: Row = Row {
    username: "ana",
    username_key: "ana",
    email: "ana@example.com",
    password_hash: HASH,
    digest_hex: DIGEST_HEX,
};

/// Inserta `row` y la busca por su email: devuelve el detalle del `Fault`.
/// La emisión del código es `now()`.
async fn fault_detail_of(row: Row) -> String {
    fault_detail_without(row, &[]).await
}

/// Como `fault_detail_of`, después de quitar de la tabla las restricciones
/// `dropped`: la única forma de guardar un dato que la migración ya impide.
async fn fault_detail_without(row: Row, dropped: &[&str]) -> String {
    fault_detail_issued_at(row, dropped, "now()").await
}

/// Como `fault_detail_without`, con la emisión del código `issued_at` (una
/// expresión SQL).
async fn fault_detail_issued_at(row: Row, dropped: &[&str], issued_at: &str) -> String {
    let url = fresh_database().await;
    let adapter = PostgresAccountAdapter::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra");
    let mut connection = PgConnection::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones");
    for constraint in dropped {
        sqlx::query(&format!(
            "ALTER TABLE accounts DROP CONSTRAINT {constraint}"
        ))
        .execute(&mut connection)
        .await
        .expect("invariante: la restricción de la migración existe");
    }
    sqlx::query(&format!(
        "INSERT INTO accounts \
         (id, username, username_key, email, password_hash, status, code_digest, \
         code_issued_at, code_failed_attempts) \
         VALUES ('acc-1', $1, $2, $3, $4, 'registered', decode($5, 'hex'), {issued_at}, 0)"
    ))
    .bind(row.username)
    .bind(row.username_key)
    .bind(row.email)
    .bind(row.password_hash)
    .bind(row.digest_hex)
    .execute(&mut connection)
    .await
    .expect("invariante: la fila de prueba se inserta");

    let fault = adapter
        .find_by_email(row.email)
        .await
        .expect_err("un dato corrupto es Fault, no una cuenta");
    fault.detail().to_string()
}

fn assert_hides(detail: &str, value: &str) {
    assert!(detail.contains("dato corrupto"), "{detail}");
    assert!(
        !detail.contains(value),
        "el detalle no lleva el valor: {detail}"
    );
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_row_that_no_longer_passes_its_value_objects_is_a_fault() {
    on_runtime(async {
        // Sin `@`: `Email` lo rechaza.
        let detail = fault_detail_of(Row {
            email: "ana.example.com",
            ..VALID
        })
        .await;

        assert_hides(&detail, "ana.example.com");
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn an_invalid_password_hash_is_a_fault_that_hides_it() {
    on_runtime(async {
        // Menos de 50 caracteres: `HashedPassword` lo rechaza.
        let detail = fault_detail_of(Row {
            password_hash: "$2b$12$short-hash-secret",
            ..VALID
        })
        .await;

        assert_hides(&detail, "short-hash-secret");
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn an_invalid_username_is_a_fault() {
    on_runtime(async {
        // Con un espacio: `Username` lo rechaza.
        let detail = fault_detail_of(Row {
            username: "ana maria",
            username_key: "ana maria",
            ..VALID
        })
        .await;

        assert_hides(&detail, "ana maria");
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_username_key_that_no_longer_matches_the_username_is_a_fault() {
    on_runtime(async {
        // Una clave vieja (otra versión de `Username::key()`, o una edición a
        // mano): `find_by_username` ya no encontraría la fila, y el índice
        // único dejaría pasar el mismo username otra vez.
        let detail = fault_detail_of(Row {
            username_key: "bea",
            ..VALID
        })
        .await;

        assert_hides(&detail, "bea");
    });
}

/// La migración exige 32 bytes (`accounts_code_digest_check`); si una
/// edición a mano la quita y guarda otro largo, el adaptador no la confunde
/// con un digest, ni lo muestra.
#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_pending_digest_of_another_length_is_a_fault() {
    on_runtime(async {
        let detail = fault_detail_without(
            Row {
                digest_hex: "a1b2c3d4e5f6",
                ..VALID
            },
            &["accounts_code_digest_check"],
        )
        .await;

        assert_hides(&detail, "a1b2c3d4e5f6");
        assert_hides(&detail, "161, 178");
    });
}

/// La migración exige una emisión finita (`accounts_code_issued_at_check`).
/// Si una edición a mano la quita y guarda `infinity`, la búsqueda responde
/// `Fault`, no un pánico del decode.
#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_pending_code_issued_at_infinity_is_a_fault() {
    on_runtime(async {
        let detail =
            fault_detail_issued_at(VALID, &["accounts_code_issued_at_check"], "'infinity'").await;

        assert!(!detail.contains(DIGEST_HEX), "{detail}");
    });
}
