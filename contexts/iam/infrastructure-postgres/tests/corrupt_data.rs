//! Lo propio de Postgres que la batería de contrato no cubre: una fila que ya
//! no pasa sus value objects (una migración o una edición a mano la dejó así)
//! es un dato corrupto. Las búsquedas responden `Fault`, sin el valor en el
//! detalle (ERR-4). Hay un caso por columna que se reconstituye, más la
//! `username_key` desalineada. Necesita la base de `TEST_DATABASE_URL`, como
//! la batería.

mod common;

use common::{fresh_database, on_runtime};
use iam_application::ports::outbound::account_repository::AccountRepository;
use iam_infrastructure_postgres::PostgresAccountAdapter;
use sqlx::{Connection, PgConnection};

const HASH: &str =
    "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

/// Una fila escrita a mano, saltando al adaptador. Por defecto, válida.
struct Row {
    username: &'static str,
    username_key: &'static str,
    email: &'static str,
    password_hash: &'static str,
    code: i32,
}

const VALID: Row = Row {
    username: "ana",
    username_key: "ana",
    email: "ana@example.com",
    password_hash: HASH,
    code: 123_123,
};

/// Inserta `row` y la busca por su email: devuelve el detalle del `Fault`.
async fn fault_detail_of(row: Row) -> String {
    let url = fresh_database().await;
    let adapter = PostgresAccountAdapter::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra");
    let mut connection = PgConnection::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones");
    sqlx::query(
        "INSERT INTO accounts \
         (id, username, username_key, email, password_hash, status, verification_code) \
         VALUES ('acc-1', $1, $2, $3, $4, 'registered', $5)",
    )
    .bind(row.username)
    .bind(row.username_key)
    .bind(row.email)
    .bind(row.password_hash)
    .bind(row.code)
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

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_pending_code_out_of_range_is_a_fault() {
    on_runtime(async {
        // Cinco dígitos: `CodeValidation` pide seis.
        let detail = fault_detail_of(Row {
            code: 12_345,
            ..VALID
        })
        .await;

        assert_hides(&detail, "12345");
    });
}
