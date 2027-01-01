//! Payloads de `VillageEntryRepository`.

/// Respuesta del almacén a un alta (PER-3). Que el slug ya exista es éxito del
/// puerto: el almacén respondió sobre su estado (ERR-3). Qué hacer con eso lo
/// decide el caso de uso (ERR-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VillageEntryInsertion {
    Inserted,
    /// Otra entrada ya tiene el slug: no se guardó nada.
    SlugTaken,
}

/// Respuesta del almacén a un `save` (D26). Que otro `save` haya ganado es
/// éxito del puerto, como un slug ocupado en el alta: el almacén respondió
/// sobre su estado (ERR-3). Qué hacer con eso lo decide el caso de uso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VillageEntrySave {
    /// La versión del agregado era la guardada: se actualizó y la versión
    /// guardada subió en 1.
    Saved,
    /// La entrada ya tiene otra versión guardada (otro `save` la cambió
    /// desde que se cargó): no se guardó nada.
    Stale,
}
