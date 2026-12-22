//! El `Fault` de una violación que el adaptador no traduce lleva el SQLSTATE, la
//! restricción y la tabla, y ningún valor de la fila (ERR-4). Postgres pone la
//! fila en el `DETAIL` («Key (id)=(…)», «Failing row contains (…)»), y el
//! `Debug` de `sqlx::Error` lo imprime. Necesita la base de
//! `TEST_DATABASE_URL`, como la batería.

mod common;

use common::{fresh_database, on_runtime};
use communities_application::ports::outbound::community_repository::CommunityRepository;
use communities_domain::model::community::{
    Community, community_id::CommunityId, community_name::CommunityName,
    community_slug::CommunitySlug, owner_id::OwnerId,
};
use communities_infrastructure_postgres::PostgresCommunityAdapter;
use kernel::Fault;
use sqlx::{Connection, PgConnection};
use std::error::Error;

const ID: &str = "id-fila-secreta";
const OWNER: &str = "5ec2e7a0-0000-4000-8000-00000000beef";
const SLUG: &str = "slug-secreto";
/// Un nombre que la restricción de prueba rechaza.
const REJECTED_NAME: &str = "Nombre secreto";

fn community(id: &str, slug: &str, name: &str) -> Community {
    Community::restore(
        CommunityId::new(id.to_string()),
        OWNER
            .parse::<OwnerId>()
            .expect("invariante: dueño de prueba válido"),
        CommunitySlug::new(slug.to_string()).expect("invariante: slug de prueba válido"),
        CommunityName::new(name.to_string()).expect("invariante: nombre de prueba válido"),
        true,
        0,
    )
}

/// El adaptador sobre una base nueva, y una conexión directa a la misma base.
async fn adapter_and_connection() -> (PostgresCommunityAdapter, PgConnection) {
    let url = fresh_database().await;
    let adapter = PostgresCommunityAdapter::connect(&url)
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
        "ALTER TABLE communities ADD CONSTRAINT test_rejects_name \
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
        "tabla communities".to_string(),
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
            .insert(&community(ID, "otra-comunidad", "Otra comunidad"))
            .await
            .expect("invariante: la primera alta entra");

        // El mismo id con otro slug: viola la clave primaria, que no es una
        // respuesta del puerto.
        let fault = adapter
            .insert(&community(ID, SLUG, "Comunidad secreta"))
            .await
            .expect_err("un id repetido es Fault");

        assert_hides(
            &fault,
            &[ID, OWNER, SLUG, "Comunidad secreta"],
            "23505",
            "communities_pkey",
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
            .insert(&community(ID, SLUG, REJECTED_NAME))
            .await
            .expect_err("una fila que viola un CHECK es Fault");

        assert_hides(
            &fault,
            &[ID, OWNER, SLUG, REJECTED_NAME],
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
            .insert(&community(ID, SLUG, "Comunidad secreta"))
            .await
            .expect("invariante: el alta entra");
        reject_the_name(&mut connection).await;

        let fault = adapter
            .save(&community(ID, SLUG, REJECTED_NAME))
            .await
            .expect_err("una fila que viola un CHECK es Fault");

        assert_hides(
            &fault,
            &[ID, OWNER, SLUG, REJECTED_NAME],
            "23514",
            "test_rejects_name",
        );
    });
}
