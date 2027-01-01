//! El `Fault` de una violación que el adaptador no traduce lleva el SQLSTATE, la
//! restricción y la tabla, y ningún valor de la fila (ERR-4). Postgres pone la
//! fila en el `DETAIL` («Key (id)=(…)», «Failing row contains (…)»), y el
//! `Debug` de `sqlx::Error` lo imprime. Necesita la base de
//! `TEST_DATABASE_URL`, como la batería.

mod common;

use amenope_application::ports::outbound::village_entry_repository::VillageEntryRepository;
use amenope_domain::model::village_entry::{
    VillageEntry, registrant_id::RegistrantId, village_id::VillageId, village_name::VillageName,
    village_slug::VillageSlug,
};
use amenope_infrastructure_postgres::PostgresVillageEntryAdapter;
use common::{fresh_database, on_runtime};
use kernel::Fault;
use sqlx::{Connection, PgConnection};
use std::error::Error;

const ID: &str = "id-fila-secreta";
const REGISTRANT: &str = "5ec2e7a0-0000-4000-8000-00000000beef";
const SLUG: &str = "slug-secreto";
/// Un nombre que la restricción de prueba rechaza.
const REJECTED_NAME: &str = "Nombre secreto";

fn village_entry(id: &str, slug: &str, name: &str) -> VillageEntry {
    VillageEntry::restore(
        VillageId::new(id.to_string()),
        REGISTRANT
            .parse::<RegistrantId>()
            .expect("invariante: dueño de prueba válido"),
        VillageSlug::new(slug.to_string()).expect("invariante: slug de prueba válido"),
        VillageName::new(name.to_string()).expect("invariante: nombre de prueba válido"),
        true,
        0,
    )
}

/// El adaptador sobre una base nueva, y una conexión directa a la misma base.
async fn adapter_and_connection() -> (PostgresVillageEntryAdapter, PgConnection) {
    let url = fresh_database().await;
    let adapter = PostgresVillageEntryAdapter::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones y migra");
    let connection = PgConnection::connect(&url)
        .await
        .expect("invariante: la base de prueba acepta conexiones");
    (adapter, connection)
}

/// Una restricción que la migración no tiene: la única forma de que una fila
/// que pasa el dominio viole un `CHECK`.
async fn reject_the_name(connection: &mut PgConnection) {
    sqlx::query(&format!(
        "ALTER TABLE village_entries ADD CONSTRAINT test_rejects_name \
         CHECK (name <> '{REJECTED_NAME}')"
    ))
    .execute(connection)
    .await
    .expect("invariante: la restricción de prueba se agrega");
}

/// Ni el `Display` ni el `Debug` del `Fault`, ni los de ningún eslabón de su
/// cadena de causas (la que imprime el `FaultReporter`), llevan alguno de
/// `values`. Sí llevan el SQLSTATE, la restricción y la tabla.
fn assert_hides(fault: &Fault, values: &[&str], sqlstate: &str, constraint: &str) {
    let mut texts = vec![fault.to_string(), format!("{fault:?}")];
    let mut link: Option<&(dyn Error + 'static)> = Some(fault.detail());
    while let Some(error) = link {
        texts.push(error.to_string());
        texts.push(format!("{error:?}"));
        link = error.source();
    }
    for text in &texts {
        for value in values {
            assert!(!text.contains(value), "el Fault lleva «{value}»: {text}");
        }
    }
    let detail = fault.detail().to_string();
    for expected in [
        format!("SQLSTATE {sqlstate}"),
        format!("restricción {constraint}"),
        "tabla village_entries".to_string(),
    ] {
        assert!(detail.contains(&expected), "falta «{expected}»: {detail}");
    }
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn an_untranslated_unique_violation_is_a_fault_without_the_row() {
    on_runtime(async {
        let (adapter, _connection) = adapter_and_connection().await;
        adapter
            .insert(&village_entry(ID, "otra-comunidad", "Otra comunidad"))
            .await
            .expect("invariante: la primera alta entra");

        // El mismo id con otro slug: viola la clave primaria, que no es una
        // respuesta del puerto.
        let fault = adapter
            .insert(&village_entry(ID, SLUG, "Comunidad secreta"))
            .await
            .expect_err("un id repetido es Fault");

        assert_hides(
            &fault,
            &[ID, REGISTRANT, SLUG, "Comunidad secreta"],
            "23505",
            "village_entries_pkey",
        );
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_check_violation_on_insert_is_a_fault_without_the_row() {
    on_runtime(async {
        let (adapter, mut connection) = adapter_and_connection().await;
        reject_the_name(&mut connection).await;

        let fault = adapter
            .insert(&village_entry(ID, SLUG, REJECTED_NAME))
            .await
            .expect_err("una fila que viola un CHECK es Fault");

        assert_hides(
            &fault,
            &[ID, REGISTRANT, SLUG, REJECTED_NAME],
            "23514",
            "test_rejects_name",
        );
    });
}

#[test]
#[ignore = "necesita Postgres: TEST_DATABASE_URL (tests/common/mod.rs)"]
fn a_check_violation_on_save_is_a_fault_without_the_row() {
    on_runtime(async {
        let (adapter, mut connection) = adapter_and_connection().await;
        adapter
            .insert(&village_entry(ID, SLUG, "Comunidad secreta"))
            .await
            .expect("invariante: el alta entra");
        reject_the_name(&mut connection).await;

        let fault = adapter
            .save(&village_entry(ID, SLUG, REJECTED_NAME))
            .await
            .expect_err("una fila que viola un CHECK es Fault");

        assert_hides(
            &fault,
            &[ID, REGISTRANT, SLUG, REJECTED_NAME],
            "23514",
            "test_rejects_name",
        );
    });
}
