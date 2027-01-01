use super::dtos::village_entry_payloads::{VillageEntryInsertion, VillageEntrySave};
use amenope_domain::model::village_entry::VillageEntry;
use kernel::{BoxFuture, Fault};

/// Persistencia de `VillageEntry`. No declara errores (ERR-3): cualquier falla
/// técnica es `Fault` (árbol B).
///
/// El alta (`insert`) y la actualización (`save`) son operaciones distintas:
/// la unicidad del slug la garantiza el almacén en el alta y la devuelve como
/// respuesta (PER-3); una lectura previa no la garantiza.
pub trait VillageEntryRepository: Send + Sync {
    /// "No existe" no es un error: `None` (ERR-1).
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a str,
    ) -> BoxFuture<'a, Result<Option<VillageEntry>, Fault>>;

    /// Alta atómica: guarda la entrada solo si ninguna otra tiene su slug.
    /// Un id repetido no es una respuesta del almacén: es `Fault`.
    fn insert<'a>(
        &'a self,
        village_entry: &'a VillageEntry,
    ) -> BoxFuture<'a, Result<VillageEntryInsertion, Fault>>;

    /// Actualiza la entrada con el mismo id solo si su versión sigue siendo
    /// la guardada, y sube la versión guardada en 1: `Saved`. Si otro `save`
    /// la cambió desde que se cargó, `Stale`, sin guardar nada (D26).
    /// Comparar y escribir es atómico: de dos `save` de la misma versión,
    /// gana uno.
    ///
    /// Solo actualiza: un id desconocido es `Fault` y no crea nada. El slug es
    /// inmutable (cambiarlo saltaría la unicidad de `insert`): un `save` con
    /// otro slug es `Fault` y no cambia nada.
    fn save<'a>(
        &'a self,
        village_entry: &'a VillageEntry,
    ) -> BoxFuture<'a, Result<VillageEntrySave, Fault>>;
}
