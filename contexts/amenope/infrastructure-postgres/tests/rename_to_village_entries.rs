//! R4b: la tabla `communities` pasa a `village_entries` con una migración
//! nueva, que solo avanza. Una fila guardada antes de esa migración sigue ahí
//! después, con su versión, y el slug sigue siendo único bajo el nombre nuevo
//! de la restricción. Necesita la base de `TEST_DATABASE_URL`, como la batería.

mod common;

use amenope_application::ports::outbound::{
    dtos::village_entry_payloads::VillageEntryInsertion,
    village_entry_repository::VillageEntryRepository,
};
use amenope_domain::model::village_entry::{
    VillageEntry, registrant_id::RegistrantId, village_id::VillageId, village_name::VillageName,
    village_slug::VillageSlug,
};
use amenope_infrastructure_postgres::PostgresVillageEntryAdapter;
use common::{fresh_database, on_runtime};
use sqlx::{Connection, PgConnection, migrate::Migrate};

/// La versión de la migración del renombre: las anteriores dejan la tabla
/// `communities`.
const RENAME: i64 = 20270101000000;

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_row_saved_before_the_rename_is_a_village_entry_after_it() {
    on_runtime(async {
        let url = fresh_database().await;
        let mut connection = PgConnection::connect(&url)
            .await
            .expect("invariante: la base de prueba acepta conexiones");
        let all = sqlx::migrate!();
        connection
            .ensure_migrations_table()
            .await
            .expect("invariante: la tabla de migraciones se crea");
        assert!(
            all.iter().any(|migration| migration.version == RENAME),
            "invariante: la migración del renombre existe"
        );
        for migration in all.iter().filter(|migration| migration.version < RENAME) {
            connection
                .apply(migration)
                .await
                .expect("invariante: las migraciones anteriores se aplican");
        }
        sqlx::query(
            "INSERT INTO communities (id, owner_id, slug, name, is_public, version) \
             VALUES ('c-1', '6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60', 'rust-chile', \
             'Rust Chile', true, 3)",
        )
        .execute(&mut connection)
        .await
        .expect("invariante: la fila de antes del renombre se inserta");

        let adapter = PostgresVillageEntryAdapter::connect(&url)
            .await
            .expect("el adaptador aplica las migraciones que faltan");

        let tables: (Option<String>, Option<String>) = sqlx::query_as(
            "SELECT to_regclass('communities')::text, to_regclass('village_entries')::text",
        )
        .fetch_one(&mut connection)
        .await
        .expect("invariante: la consulta del catálogo responde");
        assert_eq!(tables, (None, Some("village_entries".to_string())));
        // Solo estas tres, por nombre: desde PostgreSQL 18, `pg_constraint`
        // también lista los `NOT NULL` de cada columna, con nombres propios.
        let renamed = [
            "village_entries_pkey",
            "village_entries_slug_key",
            "village_entries_version_check",
        ];
        let constraints: Vec<String> = sqlx::query_scalar(
            "SELECT conname::text FROM pg_constraint \
             WHERE conrelid = 'village_entries'::regclass",
        )
        .fetch_all(&mut connection)
        .await
        .expect("invariante: la consulta del catálogo responde");
        for name in renamed {
            assert!(
                constraints.iter().any(|constraint| constraint == name),
                "falta {name} en {constraints:?}"
            );
        }
        let found = adapter
            .find_by_slug("rust-chile")
            .await
            .expect("la búsqueda responde")
            .expect("la fila de antes del renombre sigue ahí");
        assert_eq!(found.id().as_str(), "c-1");
        assert_eq!(found.name().as_str(), "Rust Chile");
        assert_eq!(found.version(), 3);
        let same_slug = VillageEntry::create(
            VillageId::new("c-2".to_string()),
            "0b7e7c1e-1f0e-4a43-9c55-3a8f4f1f2d22"
                .parse::<RegistrantId>()
                .expect("invariante: registrante de prueba válido"),
            VillageSlug::new("rust-chile".to_string()).expect("invariante: slug válido"),
            VillageName::new("Otra village".to_string()).expect("invariante: nombre válido"),
            true,
        );
        assert_eq!(
            adapter.insert(&same_slug).await.expect("el alta responde"),
            VillageEntryInsertion::SlugTaken
        );
    });
}
