//! Batería de contrato de `VillageEntryRepository` contra PostgreSQL real (PER-3,
//! PER-4). Necesita la base de `TEST_DATABASE_URL`, así que va ignorada:
//! `cargo test` la informa y el CI la corre con
//! `cargo test -p amenope-infrastructure-postgres -- --ignored`.
//! La base y su URL: `common`.

mod common;

use amenope_infrastructure_postgres::PostgresVillageEntryAdapter;
use common::{fresh_database, on_runtime};

amenope_application::village_entry_repository_contract! {
    new_adapter: PostgresVillageEntryAdapter::connect(&fresh_database().await)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra"),
    run: on_runtime,
    attributes: [ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"],
}
