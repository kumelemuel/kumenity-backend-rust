//! Contrato de `VillageEntryRepository`: el comportamiento del que depende el
//! handler. Lo pasan el doble y todos los adaptadores reales.
//!
//! El puerto no declara errores (ERR-3): cualquier falla es `Fault`, así que no
//! hay casos por variante ni escenarios de la fábrica para provocarlas. Las
//! respuestas de `insert` (`VillageEntryInsertion`) tienen un caso cada una, y la
//! unicidad, uno de altas concurrentes (PER-3). Toda entrada entra por
//! `insert`; `save` solo actualiza, y solo si la versión de la entrada
//! sigue siendo la guardada (D26): `Saved` o `Stale`, con un caso cada una y
//! uno de guardados concurrentes.
//!
//! Los casos y los helpers son `async fn`; la fábrica también es async, para
//! que un adaptador con IO real cree su pool dentro de `run`.

use super::super::super::ports::outbound::{
    dtos::village_entry_payloads::{VillageEntryInsertion, VillageEntrySave},
    village_entry_repository::VillageEntryRepository,
};
use amenope_domain::model::village_entry::{
    VillageEntry, registrant_id::RegistrantId, village_id::VillageId, village_name::VillageName,
    village_slug::VillageSlug,
};
use std::future::Future;

const REGISTRANT: &str = "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60";

fn named(id: &str, slug_value: &str, name: &str) -> VillageEntry {
    VillageEntry::create(
        VillageId::new(id.into()),
        REGISTRANT
            .parse::<RegistrantId>()
            .expect("invariante: dueño de prueba válido"),
        VillageSlug::new(slug_value.into()).expect("invariante: slug de prueba válido"),
        VillageName::new(name.into()).expect("invariante: nombre de prueba válido"),
        true,
    )
}

fn village_entry(id: &str, slug_value: &str) -> VillageEntry {
    named(id, slug_value, "Rust Chile")
}

/// Lo que expone una entrada, registrante incluido.
type Snapshot = (VillageId, RegistrantId, VillageSlug, VillageName, bool);

/// `VillageEntry` no implementa `PartialEq`: se compara por lo que expone.
fn snapshot(village_entry: &VillageEntry) -> Snapshot {
    (
        village_entry.id().clone(),
        village_entry.registrant_id().clone(),
        village_entry.slug().clone(),
        village_entry.name().clone(),
        village_entry.is_public(),
    )
}

async fn insert(
    adapter: &impl VillageEntryRepository,
    village_entry: &VillageEntry,
) -> VillageEntryInsertion {
    adapter
        .insert(village_entry)
        .await
        .expect("contrato: insert no falla con el adaptador sano")
}

async fn save(
    adapter: &impl VillageEntryRepository,
    village_entry: &VillageEntry,
) -> VillageEntrySave {
    adapter
        .save(village_entry)
        .await
        .expect("contrato: save no falla con el adaptador sano")
}

async fn find(adapter: &impl VillageEntryRepository, value: &str) -> Option<Snapshot> {
    adapter
        .find_by_slug(value)
        .await
        .expect("contrato: find_by_slug no falla con el adaptador sano")
        .as_ref()
        .map(snapshot)
}

/// La versión con la que se carga la entrada del slug, si existe.
async fn version_of(adapter: &impl VillageEntryRepository, value: &str) -> Option<u64> {
    adapter
        .find_by_slug(value)
        .await
        .expect("contrato: find_by_slug no falla con el adaptador sano")
        .map(|village_entry| village_entry.version())
}

/// Lo que se da de alta se encuentra por su slug, igual a como se guardó.
pub async fn finds_an_inserted_community_by_slug<
    R: VillageEntryRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = village_entry("c-1", "rust-chile");
    insert(&adapter, &first).await;

    assert_eq!(find(&adapter, "rust-chile").await, Some(snapshot(&first)));
}

/// Un alta nace con la versión 0, y se encuentra con esa versión (D26).
pub async fn finds_an_inserted_community_at_version_zero<
    R: VillageEntryRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &village_entry("c-1", "rust-chile")).await;

    assert_eq!(version_of(&adapter, "rust-chile").await, Some(0));
}

/// "No existe" no es un error: `find_by_slug` devuelve `None` (ERR-1).
pub async fn unknown_slug_is_none_not_an_error<R: VillageEntryRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    assert_eq!(find(&adapter, "rust-chile").await, None);
}

/// El slug se compara entero: ni prefijo ni extensión de uno guardado.
pub async fn find_by_slug_matches_the_whole_slug<
    R: VillageEntryRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &village_entry("c-1", "rust-chile")).await;

    assert_eq!(find(&adapter, "rust").await, None);
    assert_eq!(find(&adapter, "rust-chile-sur").await, None);
}

/// Con varias entradas, cada slug encuentra la suya.
pub async fn finds_each_community_by_its_own_slug<
    R: VillageEntryRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let chile = village_entry("c-1", "rust-chile");
    let peru = village_entry("c-2", "rust-peru");
    insert(&adapter, &chile).await;
    insert(&adapter, &peru).await;

    assert_eq!(find(&adapter, "rust-chile").await, Some(snapshot(&chile)));
    assert_eq!(find(&adapter, "rust-peru").await, Some(snapshot(&peru)));
}

/// Un alta con un slug libre responde `Inserted`.
pub async fn insert_with_a_free_slug_is_inserted<
    R: VillageEntryRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    assert_eq!(
        insert(&adapter, &village_entry("c-1", "rust-chile")).await,
        VillageEntryInsertion::Inserted
    );
}

/// Un alta con un slug ocupado responde `SlugTaken` y no guarda nada: la
/// entrada que ya tenía el slug sigue intacta.
pub async fn insert_with_a_taken_slug_is_slug_taken<
    R: VillageEntryRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = village_entry("c-1", "rust-chile");
    insert(&adapter, &first).await;

    let second = named("c-2", "rust-chile", "Otra comunidad");

    assert_eq!(
        insert(&adapter, &second).await,
        VillageEntryInsertion::SlugTaken
    );
    assert_eq!(find(&adapter, "rust-chile").await, Some(snapshot(&first)));
}

/// Un id repetido no es una respuesta del almacén: es el generador de ids
/// roto, como una clave primaria violada. Es `Fault` y no reemplaza nada.
pub async fn insert_with_an_existing_id_is_a_fault<
    R: VillageEntryRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let first = village_entry("c-1", "rust-chile");
    insert(&adapter, &first).await;

    let outcome = adapter.insert(&village_entry("c-1", "rust-peru")).await;

    assert!(
        outcome.is_err(),
        "contrato: un id repetido es Fault: {outcome:?}"
    );
    assert_eq!(find(&adapter, "rust-peru").await, None);
    assert_eq!(find(&adapter, "rust-chile").await, Some(snapshot(&first)));
}

/// `save` actualiza la entrada con el mismo id: no la duplica ni deja
/// visible el estado anterior.
pub async fn save_replaces_the_community_with_the_same_id<
    R: VillageEntryRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &named("c-1", "rust-chile", "Rust Chile")).await;
    let renamed = named("c-1", "rust-chile", "Rust en Chile");

    assert_eq!(save(&adapter, &renamed).await, VillageEntrySave::Saved);
    assert_eq!(find(&adapter, "rust-chile").await, Some(snapshot(&renamed)));
}

/// `save` no cambia el slug: es inmutable una vez dado de alta, y cambiarlo
/// pasaría por alto la unicidad que garantiza `insert` (PER-3). Un `save` con
/// otro slug es un invariante roto del llamador: `Fault`, sin cambiar nada.
pub async fn save_with_another_slug_is_a_fault<R: VillageEntryRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    let stored = named("c-1", "rust-chile", "Rust Chile");
    insert(&adapter, &stored).await;

    let outcome = adapter
        .save(&named("c-1", "rust-peru", "Rust en Chile"))
        .await;

    assert!(
        outcome.is_err(),
        "contrato: cambiar el slug en save es Fault: {outcome:?}"
    );
    assert_eq!(find(&adapter, "rust-chile").await, Some(snapshot(&stored)));
    assert_eq!(find(&adapter, "rust-peru").await, None);
}

/// `save` solo actualiza: con un id desconocido es un invariante roto del
/// llamador (una entrada entra por `insert`), así que es `Fault` y no crea
/// nada (D26).
pub async fn save_of_an_unknown_id_is_a_fault<R: VillageEntryRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;

    let outcome = adapter.save(&village_entry("c-1", "rust-chile")).await;

    assert!(
        outcome.is_err(),
        "contrato: save de un id desconocido es Fault: {outcome:?}"
    );
    assert_eq!(find(&adapter, "rust-chile").await, None);
}

/// La entrada del slug, como la carga el adaptador (con su versión).
async fn load(adapter: &impl VillageEntryRepository, value: &str) -> VillageEntry {
    adapter
        .find_by_slug(value)
        .await
        .expect("contrato: find_by_slug no falla con el adaptador sano")
        .expect("invariante: la comunidad del caso está guardada")
}

/// `village_entry` con otro nombre y la misma versión: lo que guardaría un caso
/// de uso después de cambiarla.
fn renamed(village_entry: &VillageEntry, name: &str) -> VillageEntry {
    VillageEntry::restore(
        village_entry.id().clone(),
        village_entry.registrant_id().clone(),
        village_entry.slug().clone(),
        VillageName::new(name.into()).expect("invariante: nombre de prueba válido"),
        village_entry.is_public(),
        village_entry.version(),
    )
}

/// Guardar con la versión vigente responde `Saved` y sube la versión
/// guardada en 1; la entrada recargada se guarda otra vez (D26).
pub async fn save_with_the_current_version_is_saved_and_bumps_it<
    R: VillageEntryRepository,
    F: Future<Output = R>,
>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &village_entry("c-1", "rust-chile")).await;
    let loaded = load(&adapter, "rust-chile").await;
    let changed = renamed(&loaded, "Rust en Chile");

    assert_eq!(save(&adapter, &changed).await, VillageEntrySave::Saved);
    let reloaded = load(&adapter, "rust-chile").await;
    assert_eq!(snapshot(&reloaded), snapshot(&changed));
    assert_eq!(reloaded.version(), loaded.version() + 1);

    assert_eq!(save(&adapter, &reloaded).await, VillageEntrySave::Saved);
    assert_eq!(
        version_of(&adapter, "rust-chile").await,
        Some(loaded.version() + 2)
    );
}

/// Dos copias cargadas de la misma versión: la primera que se guarda
/// responde `Saved`, y la segunda, `Stale`, sin guardar nada (D26).
pub async fn save_of_a_stale_copy_is_stale<R: VillageEntryRepository, F: Future<Output = R>>(
    new_adapter: impl Fn() -> F,
) {
    let adapter = new_adapter().await;
    insert(&adapter, &village_entry("c-1", "rust-chile")).await;
    let first = renamed(&load(&adapter, "rust-chile").await, "Rust en Chile");
    let second = renamed(&load(&adapter, "rust-chile").await, "Rust de Chile");

    assert_eq!(save(&adapter, &first).await, VillageEntrySave::Saved);
    assert_eq!(save(&adapter, &second).await, VillageEntrySave::Stale);

    let stored = load(&adapter, "rust-chile").await;
    assert_eq!(snapshot(&stored), snapshot(&first));
    assert_eq!(stored.version(), first.version() + 1);
}

/// Cuántas tareas guardan a la vez en cada ronda del caso concurrente de
/// `save`.
pub const SAVERS: usize = 8;

/// Slug de una ronda del caso concurrente de `save` (`save-race-a`…).
fn save_race_slug(round: usize) -> String {
    format!("save-{}", race_slug(round))
}

/// Prepara una ronda del caso concurrente de `save`: da de alta su
/// entrada y devuelve la copia cargada que todas las tareas van a guardar.
pub async fn load_for_a_save_race<R: VillageEntryRepository>(
    adapter: &R,
    round: usize,
) -> VillageEntry {
    let slug = save_race_slug(round);
    insert(adapter, &village_entry(&format!("c-save-{round}"), &slug)).await;
    renamed(&load(adapter, &slug).await, "Rust en carrera")
}

/// Una tarea del caso concurrente de `save`.
pub async fn race_to_save<R: VillageEntryRepository>(
    adapter: &R,
    village_entry: &VillageEntry,
) -> VillageEntrySave {
    save(adapter, village_entry).await
}

/// En una ronda, exactamente una tarea responde `Saved` y las demás,
/// `Stale`; la versión guardada subió una sola vez.
pub async fn one_save_wins<R: VillageEntryRepository>(
    adapter: &R,
    round: usize,
    loaded: &VillageEntry,
    outcomes: &[VillageEntrySave],
) {
    assert_eq!(outcomes.len(), SAVERS);
    assert_eq!(
        outcomes
            .iter()
            .filter(|o| **o == VillageEntrySave::Saved)
            .count(),
        1,
        "contrato: un solo save gana en la ronda {round}: {outcomes:?}"
    );
    assert_eq!(
        version_of(adapter, &save_race_slug(round)).await,
        Some(loaded.version() + 1),
        "contrato: la versión de la ronda {round} subió una vez"
    );
}

/// Cuántos hilos compiten por un mismo slug en cada ronda del caso concurrente.
pub const CONTENDERS: usize = 8;

/// Rondas del caso concurrente, cada una con su slug: una carrera que se
/// pierde a veces se ve en alguna ronda.
pub const ROUNDS: usize = 20;

/// Slug de una ronda: solo letras y guiones (`race-a`, `race-b`…).
fn race_slug(round: usize) -> String {
    let letter = char::from(b'a' + u8::try_from(round % 26).expect("invariante: < 26"));
    format!("race-{letter}")
}

fn contender_id(round: usize, contender: usize) -> String {
    format!("c-{round}-{contender}")
}

/// Un competidor del caso concurrente: un id propio, el slug de la ronda.
pub async fn contend_for_a_slug<R: VillageEntryRepository>(
    adapter: &R,
    round: usize,
    contender: usize,
) -> VillageEntryInsertion {
    let contender_entry = village_entry(&contender_id(round, contender), &race_slug(round));
    insert(adapter, &contender_entry).await
}

/// En una ronda, exactamente un competidor guarda; los demás ven `SlugTaken`.
/// Devuelve el índice del ganador.
pub fn one_contender_wins(round: usize, outcomes: &[VillageEntryInsertion]) -> usize {
    let winners: Vec<usize> = outcomes
        .iter()
        .enumerate()
        .filter(|(_, o)| **o == VillageEntryInsertion::Inserted)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(
        winners.len(),
        1,
        "contrato: un solo alta gana el slug en la ronda {round}: {outcomes:?}"
    );
    assert_eq!(outcomes.len(), CONTENDERS);
    winners[0]
}

/// Después de la ronda, el slug es del ganador.
pub async fn the_slug_belongs_to_the_winner<R: VillageEntryRepository>(
    adapter: &R,
    round: usize,
    winner: usize,
) {
    let found = find(adapter, &race_slug(round)).await;
    assert_eq!(
        found.map(|(id, ..)| id.as_str().to_string()),
        Some(contender_id(round, winner)),
        "contrato: el slug de la ronda {round} es del ganador"
    );
}

/// Genera un `#[test]` por caso del contrato de `VillageEntryRepository`.
///
/// - `new_adapter`: expresión que construye un adaptador nuevo y vacío. Se
///   evalúa en un módulo hijo del que invoca la macro (`use super::*`), y
///   siempre dentro de un future que ejecuta `run`: puede esperar (`.await`),
///   y un adaptador con IO real crea ahí su pool, en su runtime.
/// - `attributes` (opcional): atributos para cada test generado. Una batería
///   contra una base real lleva `attributes: [ignore = "…"]` y corre con
///   `-- --ignored`.
/// - `run`: cómo ejecutar cada future (`block_on` para el doble y el adaptador
///   en memoria, o un runtime real). El caso concurrente lo llama desde varios
///   hilos a la vez.
///
/// Un caso nuevo se agrega aquí y como `async fn` arriba.
#[macro_export]
macro_rules! village_entry_repository_contract {
    (new_adapter: $new_adapter:expr, run: $run:expr $(,)?) => {
        $crate::village_entry_repository_contract! {
            new_adapter: $new_adapter,
            run: $run,
            attributes: [],
        }
    };
    (
        new_adapter: $new_adapter:expr,
        run: $run:expr,
        attributes: [$($attribute:meta),* $(,)?] $(,)?
    ) => {
        mod village_entry_repository_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts::village_entry_repository as contract;

            #[test]
            $(#[$attribute])*
            fn finds_an_inserted_community_by_slug() {
                ($run)(contract::finds_an_inserted_community_by_slug(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn finds_an_inserted_community_at_version_zero() {
                ($run)(contract::finds_an_inserted_community_at_version_zero(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn unknown_slug_is_none_not_an_error() {
                ($run)(contract::unknown_slug_is_none_not_an_error(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn find_by_slug_matches_the_whole_slug() {
                ($run)(contract::find_by_slug_matches_the_whole_slug(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn finds_each_community_by_its_own_slug() {
                ($run)(contract::finds_each_community_by_its_own_slug(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_a_free_slug_is_inserted() {
                ($run)(contract::insert_with_a_free_slug_is_inserted(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_a_taken_slug_is_slug_taken() {
                ($run)(contract::insert_with_a_taken_slug_is_slug_taken(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn insert_with_an_existing_id_is_a_fault() {
                ($run)(contract::insert_with_an_existing_id_is_a_fault(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn save_replaces_the_community_with_the_same_id() {
                ($run)(contract::save_replaces_the_community_with_the_same_id(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn save_with_another_slug_is_a_fault() {
                ($run)(contract::save_with_another_slug_is_a_fault(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn save_of_an_unknown_id_is_a_fault() {
                ($run)(contract::save_of_an_unknown_id_is_a_fault(|| async { $new_adapter }));
            }

            #[test]
            $(#[$attribute])*
            fn save_with_the_current_version_is_saved_and_bumps_it() {
                ($run)(contract::save_with_the_current_version_is_saved_and_bumps_it(
                    || async { $new_adapter },
                ));
            }

            #[test]
            $(#[$attribute])*
            fn save_of_a_stale_copy_is_stale() {
                ($run)(contract::save_of_a_stale_copy_is_stale(|| async { $new_adapter }));
            }

            /// D26: en cada ronda, tareas que cargaron la misma versión
            /// guardan a la vez, en hilos reales soltados por una barrera.
            #[test]
            $(#[$attribute])*
            fn concurrent_saves_of_a_version_keep_one() {
                let adapter = ($run)(async { $new_adapter });
                for round in 0..contract::ROUNDS {
                    let loaded = ($run)(contract::load_for_a_save_race(&adapter, round));
                    let barrier = std::sync::Barrier::new(contract::SAVERS);
                    let outcomes: Vec<_> = std::thread::scope(|scope| {
                        let savers: Vec<_> = (0..contract::SAVERS)
                            .map(|_| {
                                let (adapter, barrier, loaded) = (&adapter, &barrier, &loaded);
                                scope.spawn(move || {
                                    barrier.wait();
                                    ($run)(contract::race_to_save(adapter, loaded))
                                })
                            })
                            .collect();
                        savers
                            .into_iter()
                            .map(|s| {
                                s.join()
                                    .expect("contrato: una tarea no entra en pánico")
                            })
                            .collect()
                    });
                    ($run)(contract::one_save_wins(&adapter, round, &loaded, &outcomes));
                }
            }

            /// PER-3: en cada ronda, altas concurrentes del mismo slug en hilos
            /// reales, soltadas a la vez por una barrera.
            #[test]
            $(#[$attribute])*
            fn concurrent_inserts_of_a_slug_keep_one() {
                let adapter = ($run)(async { $new_adapter });
                for round in 0..contract::ROUNDS {
                    let barrier = std::sync::Barrier::new(contract::CONTENDERS);
                    let outcomes: Vec<_> = std::thread::scope(|scope| {
                        let contenders: Vec<_> = (0..contract::CONTENDERS)
                            .map(|contender| {
                                let (adapter, barrier) = (&adapter, &barrier);
                                scope.spawn(move || {
                                    barrier.wait();
                                    ($run)(contract::contend_for_a_slug(adapter, round, contender))
                                })
                            })
                            .collect();
                        contenders
                            .into_iter()
                            .map(|c| {
                                c.join()
                                    .expect("contrato: un competidor no entra en pánico")
                            })
                            .collect()
                    });
                    let winner = contract::one_contender_wins(round, &outcomes);
                    ($run)(contract::the_slug_belongs_to_the_winner(
                        &adapter, round, winner,
                    ));
                }
            }
        }
    };
}
