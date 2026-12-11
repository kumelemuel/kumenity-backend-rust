//! Lo propio de Postgres que la batería de contrato no cubre: una fila que ya
//! no pasa sus value objects (una migración o una edición a mano la dejó así)
//! es un dato corrupto. `find_by_slug` responde `Fault`, sin el valor en el
//! detalle (ERR-4). Necesita la base de `TEST_DATABASE_URL`, como la batería.

mod common;

use common::{fresh_database, on_runtime};
use communities_application::ports::outbound::community_repository::CommunityRepository;
use communities_infrastructure_postgres::PostgresCommunityAdapter;
use sqlx::{Connection, PgConnection};

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_row_that_no_longer_passes_its_value_objects_is_a_fault() {
    on_runtime(async {
        let url = fresh_database().await;
        let adapter = PostgresCommunityAdapter::connect(&url)
            .await
            .expect("invariante: la base de prueba acepta conexiones y migra");
        // Un nombre de dos caracteres: `CommunityName` pide al menos cinco.
        let mut connection = PgConnection::connect(&url)
            .await
            .expect("invariante: la base de prueba acepta conexiones");
        sqlx::query(
            "INSERT INTO communities (id, owner_id, slug, name, is_public) \
             VALUES ('c-1', '6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60', 'rust-chile', 'zq', true)",
        )
        .execute(&mut connection)
        .await
        .expect("invariante: la fila de prueba se inserta");

        let outcome = adapter.find_by_slug("rust-chile").await;

        let fault = outcome.expect_err("un dato corrupto es Fault, no una comunidad");
        let detail = fault.detail().to_string();
        assert!(detail.contains("dato corrupto"), "{detail}");
        assert!(
            !detail.contains("zq"),
            "el detalle no lleva el valor: {detail}"
        );
    });
}
