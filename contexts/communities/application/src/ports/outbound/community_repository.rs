use communities_domain::model::community::Community;
use shared::{BoxFuture, Fault};

/// Persistencia de `Community`. No declara errores (ERR-3): cualquier falla
/// técnica es `Fault` (árbol B).
pub trait CommunityRepository: Send + Sync {
    /// "No existe" no es un error: `None` (ERR-1).
    fn find_by_slug<'a>(&'a self, slug: &'a str)
    -> BoxFuture<'a, Result<Option<Community>, Fault>>;

    fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<(), Fault>>;
}
