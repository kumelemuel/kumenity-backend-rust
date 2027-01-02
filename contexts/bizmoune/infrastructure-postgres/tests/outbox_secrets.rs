//! D48, lo que el outbox guarda del código, leído de la fila tal como quedó
//! en la base: nunca el código en claro, y, una vez procesado el evento,
//! tampoco el código sellado. La batería no lo ve: solo mira a través del
//! puerto. Necesita la base de `TEST_DATABASE_URL`, como la batería.

mod common;

use bizmoune_application::{
    ports::outbound::{
        account_outbox_repository::AccountOutboxRepository, account_repository::AccountRepository,
    },
    testing::FixedVerificationCodeSealingAdapter,
};
use bizmoune_domain::model::account::{
    Account, account_factory::AccountFactory, account_id::AccountId, code_digest::CodeDigest,
    hashed_password::HashedPassword,
};
use bizmoune_infrastructure_postgres::PostgresAccountAdapter;
use common::{fresh_database, on_runtime};
use sqlx::{Connection, PgConnection};
use std::time::{Duration, SystemTime};

const HASH: &str =
    "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

/// El código del alta.
const CODE: u32 = 424_242;

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

/// Una cuenta nueva con su evento: el código sellado como lo sella
/// application.
fn created() -> Account {
    Account::create(
        AccountId::new("id-ana".into()),
        AccountFactory::draft("ana".into(), "ana@example.com".into(), "password123")
            .expect("invariante: borrador de prueba válido"),
        HashedPassword::new(HASH.into()).expect("invariante: hash de prueba válido"),
        CodeDigest::new([1; CodeDigest::LEN]),
        FixedVerificationCodeSealingAdapter::sealed_of(CODE),
        now(),
    )
}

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

/// Cada fila del outbox entera, como texto: todas sus columnas, los bytes en
/// hexadecimal.
async fn outbox_rows(connection: &mut PgConnection) -> Vec<String> {
    sqlx::query_scalar("SELECT row_to_json(o)::text FROM account_outbox o ORDER BY id")
        .fetch_all(connection)
        .await
        .expect("invariante: el outbox se lee")
}

/// `sealed_code` de cada fila del outbox.
async fn sealed_codes(connection: &mut PgConnection) -> Vec<Option<Vec<u8>>> {
    sqlx::query_scalar("SELECT sealed_code FROM account_outbox ORDER BY id")
        .fetch_all(connection)
        .await
        .expect("invariante: el outbox se lee")
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn the_outbox_never_stores_the_code_in_clear() {
    on_runtime(async {
        let (adapter, mut connection) = adapter_and_connection().await;

        adapter.insert(&created()).await.expect("el alta se guarda");

        let rows = outbox_rows(&mut connection).await;
        assert_eq!(rows.len(), 1, "{rows:?}");
        let in_clear = [
            CODE.to_string(),
            hex(&CODE.to_be_bytes()),
            hex(&CODE.to_le_bytes()),
        ];
        for shown in in_clear {
            assert!(!rows[0].contains(&shown), "{shown} en {}", rows[0]);
        }
        // Del código, solo el sellado, tal como llegó.
        assert_eq!(
            sealed_codes(&mut connection).await,
            [Some(
                FixedVerificationCodeSealingAdapter::sealed_of(CODE)
                    .as_bytes()
                    .to_vec()
            )]
        );
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_processed_event_no_longer_keeps_the_sealed_code() {
    on_runtime(async {
        let (adapter, mut connection) = adapter_and_connection().await;
        adapter.insert(&created()).await.expect("el alta se guarda");
        let outbox = adapter.outbox();
        let claimed = outbox
            .claim_due(now(), now() + Duration::from_secs(60), 10)
            .await
            .expect("claim_due responde")
            .entries;

        outbox
            .mark_processed(claimed[0].id, now())
            .await
            .expect("mark_processed responde");

        assert_eq!(sealed_codes(&mut connection).await, [None]);
        let processed: Vec<bool> =
            sqlx::query_scalar("SELECT processed_at IS NOT NULL FROM account_outbox")
                .fetch_all(&mut connection)
                .await
                .expect("invariante: el outbox se lee");
        assert_eq!(processed, [true]);
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_set_aside_event_no_longer_keeps_the_sealed_code_and_keeps_its_cause() {
    on_runtime(async {
        let (adapter, mut connection) = adapter_and_connection().await;
        adapter.insert(&created()).await.expect("el alta se guarda");
        let outbox = adapter.outbox();
        let claimed = outbox
            .claim_due(now(), now() + Duration::from_secs(60), 10)
            .await
            .expect("claim_due responde")
            .entries;

        outbox
            .set_aside(claimed[0].id, "dato corrupto: prueba", now())
            .await
            .expect("set_aside responde");

        assert_eq!(sealed_codes(&mut connection).await, [None]);
        let set_aside: Vec<(Option<String>, bool, Option<i64>)> = sqlx::query_as(
            "SELECT set_aside_cause, processed_at IS NULL, \
             EXTRACT(EPOCH FROM set_aside_at)::BIGINT FROM account_outbox",
        )
        .fetch_all(&mut connection)
        .await
        .expect("invariante: el outbox se lee");
        let at = now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .expect("invariante: después de 1970")
            .as_secs();
        assert_eq!(
            set_aside,
            [(
                Some("dato corrupto: prueba".to_string()),
                true,
                Some(i64::try_from(at).expect("invariante: cabe en i64"))
            )]
        );
    });
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
