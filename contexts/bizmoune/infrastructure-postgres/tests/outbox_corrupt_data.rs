//! Lo propio de Postgres que la batería de contrato no cubre: una fila del
//! outbox que ya no se reconstituye (una migración o una edición a mano la
//! dejó así) no hace fallar a las demás. `claim_due` la devuelve en
//! `unreadable`, con la causa y sin el dato (ERR-4), y entrega las que sí se
//! leen. Necesita la base de `TEST_DATABASE_URL`, como la batería.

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

fn created(username: &str) -> Account {
    Account::create(
        AccountId::new(format!("id-{username}")),
        AccountFactory::draft(
            username.into(),
            format!("{username}@example.com"),
            "password123",
        )
        .expect("invariante: borrador de prueba válido"),
        HashedPassword::new(HASH.into()).expect("invariante: hash de prueba válido"),
        CodeDigest::new([1; CodeDigest::LEN]),
        SealedCode::new(vec![9; 34]),
        now(),
    )
}

/// Las altas de "ana" y "bea", con el evento de "ana" cambiado por
/// `corruption` (un `UPDATE … SET`), después de quitar las restricciones
/// `dropped`: la única forma de guardar un dato que la migración ya impide.
/// Responde el adaptador y una conexión aparte.
async fn with_the_first_event_corrupted(
    corruption: &str,
    dropped: &[&str],
) -> (PostgresAccountAdapter, PgConnection) {
    let url = fresh_database().await;
    let adapter = PostgresAccountAdapter::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra");
    let mut connection = PgConnection::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones");
    adapter
        .insert(&created("ana"))
        .await
        .expect("el alta se guarda");
    adapter
        .insert(&created("bea"))
        .await
        .expect("el alta se guarda");
    for constraint in dropped {
        sqlx::query(&format!(
            "ALTER TABLE account_outbox DROP CONSTRAINT {constraint}"
        ))
        .execute(&mut connection)
        .await
        .expect("invariante: la restricción de la migración existe");
    }
    sqlx::query(&format!(
        "UPDATE account_outbox SET {corruption} WHERE account_id = 'id-ana'"
    ))
    .execute(&mut connection)
    .await
    .expect("invariante: la fila de ana existe");
    (adapter, connection)
}

/// Toma lo que hay y comprueba que solo el evento de "bea" se lee, y que el
/// de "ana" vuelve ilegible, sin `shown` en la causa. Responde la causa.
async fn only_bea_is_readable(adapter: &PostgresAccountAdapter, shown: &str) -> String {
    let claim = adapter
        .outbox()
        .claim_due(now(), now() + Duration::from_secs(60), 10)
        .await
        .expect("una fila corrupta no hace fallar claim_due");

    assert_eq!(claim.entries.len(), 1, "{claim:?}");
    assert_eq!(claim.entries[0].id, 2);
    assert_eq!(claim.unreadable.len(), 1, "{claim:?}");
    assert_eq!(claim.unreadable[0].id, 1);
    let cause = claim.unreadable[0].cause.clone();
    assert!(cause.starts_with("dato corrupto"), "{cause}");
    assert!(!cause.contains(shown), "{cause}");
    cause
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn an_event_with_an_invalid_email_is_unreadable_and_the_next_one_is_claimed() {
    on_runtime(async {
        let (adapter, _connection) =
            with_the_first_event_corrupted("email = 'no-es-un-email'", &[]).await;

        only_bea_is_readable(&adapter, "no-es-un-email").await;
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn an_event_of_an_unknown_kind_is_unreadable_and_the_next_one_is_claimed() {
    on_runtime(async {
        let (adapter, _connection) = with_the_first_event_corrupted(
            "kind = 'tipo-inventado'",
            &["account_outbox_kind_check"],
        )
        .await;

        only_bea_is_readable(&adapter, "tipo-inventado").await;
    });
}

/// Apartado, el evento ilegible guarda su causa, pierde su código sellado y
/// no se vuelve a tomar, ni siquiera vencido su turno.
#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_set_aside_unreadable_event_keeps_its_cause_and_is_not_claimed_again() {
    on_runtime(async {
        let (adapter, mut connection) =
            with_the_first_event_corrupted("email = 'no-es-un-email'", &[]).await;
        let cause = only_bea_is_readable(&adapter, "no-es-un-email").await;

        adapter
            .outbox()
            .set_aside(1, &cause, now())
            .await
            .expect("set_aside responde");
        let later = now() + Duration::from_secs(3600);
        let claim = adapter
            .outbox()
            .claim_due(later, later + Duration::from_secs(60), 10)
            .await
            .expect("claim_due responde");

        assert!(claim.unreadable.is_empty(), "{claim:?}");
        assert_eq!(
            claim
                .entries
                .iter()
                .map(|entry| entry.id)
                .collect::<Vec<_>>(),
            [2]
        );
        let row: (Option<String>, bool) = sqlx::query_as(
            "SELECT set_aside_cause, sealed_code IS NULL FROM account_outbox WHERE id = 1",
        )
        .fetch_one(&mut connection)
        .await
        .expect("invariante: la fila de ana existe");
        assert_eq!(row, (Some(cause), true));
    });
}
