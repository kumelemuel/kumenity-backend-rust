use super::dtos::account_payloads::{AccountInsertion, AccountSave};
use bizmoune_domain::model::account::{Account, username::Username};
use kernel::{BoxFuture, Fault};

/// Persistencia de `Account`. No declara errores (ERR-3): cualquier falla
/// técnica es `Fault` (árbol B).
///
/// El alta (`insert`) y la actualización (`save`) son operaciones distintas:
/// la unicidad del email y del username la garantiza el almacén en el alta y
/// la devuelve como respuesta (PER-3); una lectura previa no la garantiza.
pub trait AccountRepository: Send + Sync {
    fn find_by_username<'a>(
        &'a self,
        username: &'a Username,
    ) -> BoxFuture<'a, Result<Option<Account>, Fault>>;

    fn find_by_email<'a>(&'a self, email: &'a str)
    -> BoxFuture<'a, Result<Option<Account>, Fault>>;

    /// Alta atómica: guarda la cuenta solo si ninguna otra tiene su email ni
    /// su username (por `Username::key()`). Si chocan las dos claves, responde
    /// cualquiera de las dos. Un id repetido no es una respuesta del almacén:
    /// es `Fault`.
    fn insert<'a>(&'a self, account: &'a Account)
    -> BoxFuture<'a, Result<AccountInsertion, Fault>>;

    /// Actualiza la cuenta con el mismo id solo si su versión sigue siendo la
    /// guardada, y sube la versión guardada en 1: `Saved`. Si otro `save` la
    /// cambió desde que se cargó, `Stale`, sin guardar nada (D26). Comparar y
    /// escribir es atómico: de dos `save` de la misma versión, gana uno.
    ///
    /// Solo actualiza: un id desconocido es `Fault` y no crea nada. El email
    /// y el username son inmutables (cambiarlos saltaría la unicidad de
    /// `insert`): un `save` con otro es `Fault` y no cambia nada.
    fn save<'a>(&'a self, account: &'a Account) -> BoxFuture<'a, Result<AccountSave, Fault>>;
}
