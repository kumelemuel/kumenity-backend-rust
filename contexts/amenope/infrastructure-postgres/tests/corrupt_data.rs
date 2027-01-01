//! Lo propio de Postgres que la batería de contrato no cubre: una fila que ya
//! no pasa sus value objects (una migración o una edición a mano la dejó así)
//! es un dato corrupto. `find_by_slug` responde `Fault`, sin el valor en el
//! detalle (ERR-4). Hay un caso por columna que se reconstituye. Necesita la
//! base de `TEST_DATABASE_URL`, como la batería.

mod common;

use amenope_application::ports::outbound::village_entry_repository::VillageEntryRepository;
use amenope_infrastructure_postgres::PostgresVillageEntryAdapter;
use common::{fresh_database, on_runtime};
use sqlx::{Connection, PgConnection};

/// Una fila escrita a mano, saltando al adaptador. Por defecto, válida.
struct Row {
    registrant_id: &'static str,
    slug: &'static str,
    name: &'static str,
}

const VALID: Row = Row {
    registrant_id: "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60",
    slug: "rust-chile",
    name: "Rust Chile",
};

/// Inserta `row` y la busca por su slug: devuelve el detalle del `Fault`.
async fn fault_detail_of(row: Row) -> String {
    let url = fresh_database().await;
    let adapter = PostgresVillageEntryAdapter::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra");
    let mut connection = PgConnection::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones");
    sqlx::query(
        "INSERT INTO village_entries (id, owner_id, slug, name, is_public) \
         VALUES ('c-1', $1, $2, $3, true)",
    )
    .bind(row.registrant_id)
    .bind(row.slug)
    .bind(row.name)
    .execute(&mut connection)
    .await
    .expect("invariante: la fila de prueba se inserta");

    let fault = adapter
        .find_by_slug(row.slug)
        .await
        .expect_err("un dato corrupto es Fault, no una comunidad");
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
        // Un nombre de dos caracteres: `VillageName` pide al menos cinco.
        let detail = fault_detail_of(Row {
            name: "zq",
            ..VALID
        })
        .await;

        assert_hides(&detail, "zq");
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn an_invalid_slug_is_a_fault() {
    on_runtime(async {
        // Con un guion bajo: `VillageSlug` lo rechaza.
        let detail = fault_detail_of(Row {
            slug: "rust_chile",
            ..VALID
        })
        .await;

        assert_hides(&detail, "rust_chile");
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn an_invalid_owner_is_a_fault() {
    on_runtime(async {
        // No es un UUID: `RegistrantId` lo rechaza.
        let detail = fault_detail_of(Row {
            registrant_id: "owner-not-a-uuid",
            ..VALID
        })
        .await;

        assert_hides(&detail, "owner-not-a-uuid");
    });
}
