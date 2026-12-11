//! Lo propio de Postgres que la batería de contrato no cubre: una fila que ya
//! no pasa sus value objects (una migración o una edición a mano la dejó así)
//! es un dato corrupto. Las búsquedas responden `Fault`, sin el valor en el
//! detalle (ERR-4). Necesita la base de `TEST_DATABASE_URL`, como la batería.

mod common;

use common::{fresh_database, on_runtime};
use iam_application::ports::outbound::account_repository::AccountRepository;
use iam_infrastructure_postgres::PostgresAccountAdapter;
use sqlx::{Connection, PgConnection};

const HASH: &str =
    "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

/// Inserta una fila a mano, saltando al adaptador, y busca su email.
async fn find_row(email: &str, password_hash: &str, code: i32) -> String {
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
         VALUES ('acc-1', 'ana', 'ana', $1, $2, 'registered', $3)",
    )
    .bind(email)
    .bind(password_hash)
    .bind(code)
    .execute(&mut connection)
    .await
    .expect("invariante: la fila de prueba se inserta");

    let fault = adapter
        .find_by_email(email)
        .await
        .expect_err("un dato corrupto es Fault, no una cuenta");
    fault.detail().to_string()
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_row_that_no_longer_passes_its_value_objects_is_a_fault() {
    on_runtime(async {
        // Sin `@`: `Email` lo rechaza.
        let detail = find_row("ana.example.com", HASH, 123_123).await;

        assert!(detail.contains("dato corrupto"), "{detail}");
        assert!(
            !detail.contains("ana.example.com"),
            "el detalle no lleva el valor: {detail}"
        );
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_pending_code_out_of_range_is_a_fault() {
    on_runtime(async {
        // Cinco dígitos: `CodeValidation` pide seis.
        let detail = find_row("ana@example.com", HASH, 12_345).await;

        assert!(detail.contains("dato corrupto"), "{detail}");
        assert!(
            !detail.contains("12345"),
            "el detalle no lleva el valor: {detail}"
        );
    });
}
