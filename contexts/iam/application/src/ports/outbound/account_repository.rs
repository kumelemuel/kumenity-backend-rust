use iam_domain::model::account::{Account, username::Username};
use kernel::{BoxFuture, Fault};

/// Persistencia de cuentas. No declara errores (ERR-3): cualquier falla técnica
/// es `Fault` (árbol B). "No existe" no es un error: `find_*` devuelve `None`.
pub trait AccountRepository: Send + Sync {
    /// Busca por la clave del username (`Username::key()`, D13 b), calculada
    /// en Rust y comparada literalmente; devuelve la cuenta con su username en
    /// la forma escrita al registrarse.
    fn find_by_username<'a>(
        &'a self,
        username: &'a Username,
    ) -> BoxFuture<'a, Result<Option<Account>, Fault>>;

    fn find_by_email<'a>(&'a self, email: &'a str)
    -> BoxFuture<'a, Result<Option<Account>, Fault>>;

    fn save<'a>(&'a self, account: &'a Account) -> BoxFuture<'a, Result<(), Fault>>;
}
