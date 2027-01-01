//! D48, lo propio de Postgres que la batería no cubre: la cuenta y sus
//! eventos van en una transacción. Si escribir el evento falla (aquí, una
//! trigger que la migración no tiene y que rechaza toda fila nueva del
//! outbox), la cuenta tampoco se guarda: ni el alta ni el `save`. Necesita la
//! base de `TEST_DATABASE_URL`, como la batería.

mod common;

use bizmoune_application::ports::outbound::{
    account_outbox_repository::AccountOutboxRepository, account_repository::AccountRepository,
};
use bizmoune_domain::model::account::{
    Account, account_factory::AccountFactory, account_id::AccountId, code_digest::CodeDigest,
    hashed_password::HashedPassword, sealed_code::SealedCode,
};
use bizmoune_infrastructure_postgres::PostgresAccountAdapter;
use common::{fresh_database, on_runtime};
use sqlx::{Connection, PgConnection};
use std::time::{Duration, SystemTime};

const HASH: &str =
    "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

fn created() -> Account {
    Account::create(
        AccountId::new("id-ana".into()),
        AccountFactory::draft("ana".into(), "ana@example.com".into(), "password123")
            .expect("invariante: borrador de prueba válido"),
        HashedPassword::new(HASH.into()).expect("invariante: hash de prueba válido"),
        CodeDigest::new([1; CodeDigest::LEN]),
        SealedCode::new(vec![1; 32]),
        now(),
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

/// Desde aquí, un trigger rechaza toda fila nueva del outbox; las que ya hay
/// se siguen leyendo y actualizando.
async fn reject_new_events(connection: &mut PgConnection) {
    for statement in [
        "CREATE FUNCTION test_rejects_events() RETURNS trigger LANGUAGE plpgsql AS \
         $$ BEGIN RAISE EXCEPTION 'test: el outbox rechaza el evento'; END $$",
        "CREATE TRIGGER test_rejects_events BEFORE INSERT ON account_outbox \
         FOR EACH ROW EXECUTE FUNCTION test_rejects_events()",
    ] {
        sqlx::query(statement)
            .execute(&mut *connection)
            .await
            .expect("invariante: el trigger de prueba se agrega");
    }
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn an_insert_whose_event_fails_saves_no_account() {
    on_runtime(async {
        let (adapter, mut connection) = adapter_and_connection().await;
        reject_new_events(&mut connection).await;

        let result = adapter.insert(&created()).await;

        assert!(result.is_err(), "{result:?}");
        let found = adapter
            .find_by_email("ana@example.com")
            .await
            .expect("find_by_email responde");
        assert!(found.is_none(), "la cuenta no quedó guardada sin su evento");
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_save_whose_event_fails_saves_no_change() {
    on_runtime(async {
        let (adapter, mut connection) = adapter_and_connection().await;
        adapter.insert(&created()).await.expect("el alta se guarda");
        let loaded = adapter
            .find_by_email("ana@example.com")
            .await
            .expect("find_by_email responde")
            .expect("la cuenta está guardada");
        let renewed = loaded
            .renew_code(
                CodeDigest::new([2; CodeDigest::LEN]),
                SealedCode::new(vec![2; 32]),
                now() + Duration::from_secs(60),
            )
            .expect("invariante: la cuenta sigue pendiente");
        reject_new_events(&mut connection).await;

        let result = adapter.save(&renewed).await;

        assert!(result.is_err(), "{result:?}");
        let stored = adapter
            .find_by_email("ana@example.com")
            .await
            .expect("find_by_email responde")
            .expect("la cuenta está guardada");
        assert_eq!(stored.version(), 0, "el save no quedó sin su evento");
        assert_eq!(stored.status(), loaded.status());
        let outbox = adapter
            .outbox()
            .claim_due(
                now() + Duration::from_secs(120),
                now() + Duration::from_secs(180),
                10,
            )
            .await
            .expect("claim_due responde");
        assert_eq!(outbox.len(), 1, "solo el evento del alta: {outbox:?}");
    });
}
