//! Baterías de contrato de `AccountRepository` y de su outbox (D48) contra
//! PostgreSQL real (PER-3, PER-4). Necesita la base de `TEST_DATABASE_URL`, así que va ignorada:
//! `cargo test` la informa y el CI la corre con
//! `cargo test -p bizmoune-infrastructure-postgres -- --ignored`.
//! La base y su URL: `common`.

mod common;

use bizmoune_infrastructure_postgres::PostgresAccountAdapter;
use common::{fresh_database, on_runtime};

bizmoune_application::account_repository_contract! {
    new_adapter: PostgresAccountAdapter::connect(&fresh_database().await)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra"),
    run: on_runtime,
    attributes: [ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"],
}

bizmoune_application::account_outbox_repository_contract! {
    new_adapters: {
        let accounts = PostgresAccountAdapter::connect(&fresh_database().await)
            .await
            .expect("invariante: la base de prueba acepta conexiones y migra");
        let outbox = accounts.outbox();
        (accounts, outbox)
    },
    run: on_runtime,
    attributes: [ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"],
}
