use crate::sql_fault::{fault, migration_fault};
use communities_application::ports::outbound::{
    community_repository::CommunityRepository,
    dtos::community_payloads::{CommunityInsertion, CommunitySave},
};
use communities_domain::model::community::{
    Community, community_id::CommunityId, community_name::CommunityName,
    community_slug::CommunitySlug, owner_id::OwnerId,
};
use kernel::{BoxFuture, Fault};
use sqlx::{
    FromRow, Row,
    postgres::{PgPool, PgPoolOptions, PgRow},
};

/// Nombre del índice único del slug (migración `create_communities`): su
/// violación es `SlugTaken`; cualquier otra, `Fault` (PER-3).
const SLUG_KEY: &str = "communities_slug_key";

/// Adaptador de `CommunityRepository` sobre PostgreSQL.
pub struct PostgresCommunityAdapter {
    pool: PgPool,
}

impl PostgresCommunityAdapter {
    /// Abre el pool y aplica las migraciones pendientes (embebidas en el
    /// binario). Un error aquí es de arranque: lo informa `main`.
    pub async fn connect(url: &str) -> Result<Self, Fault> {
        let pool = PgPoolOptions::new().connect(url).await.map_err(fault)?;
        sqlx::migrate!().run(&pool).await.map_err(migration_fault)?;
        Ok(Self { pool })
    }

    /// El slug guardado de la comunidad, si existe. El slug nunca cambia y
    /// no hay bajas: lo que se lee aquí es lo que vio el `UPDATE` anterior.
    async fn stored_slug(&self, id: &CommunityId) -> Result<Option<String>, Fault> {
        sqlx::query_scalar("SELECT slug FROM communities WHERE id = $1")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(fault)
    }
}

/// La fila, privada del adaptador: el modelo de persistencia no sale de aquí.
struct CommunityRow {
    id: String,
    owner_id: String,
    slug: String,
    name: String,
    is_public: bool,
    version: i64,
}

impl FromRow<'_, PgRow> for CommunityRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            owner_id: row.try_get("owner_id")?,
            slug: row.try_get("slug")?,
            name: row.try_get("name")?,
            is_public: row.try_get("is_public")?,
            version: row.try_get("version")?,
        })
    }
}

impl CommunityRow {
    /// Reconstituye el agregado (HEX-7). Un dato que ya no pasa su value
    /// object es un dato corrupto: árbol B, sin el valor en el mensaje (ERR-4).
    fn into_community(self) -> Result<Community, Fault> {
        let owner_id = self
            .owner_id
            .parse::<OwnerId>()
            .map_err(|_| Fault::new("dato corrupto: dueño persistido inválido"))?;
        let slug = CommunitySlug::new(self.slug)
            .map_err(|_| Fault::new("dato corrupto: slug persistido inválido"))?;
        let name = CommunityName::new(self.name)
            .map_err(|_| Fault::new("dato corrupto: nombre persistido inválido"))?;
        let version = u64::try_from(self.version)
            .map_err(|_| Fault::new("dato corrupto: versión persistida negativa"))?;
        Ok(Community::restore(
            CommunityId::new(self.id),
            owner_id,
            slug,
            name,
            self.is_public,
            version,
        ))
    }
}

/// La versión en su columna `BIGINT`.
fn stored_version(version: u64) -> i64 {
    i64::try_from(version).expect("invariante: una versión cabe en BIGINT")
}

impl CommunityRepository for PostgresCommunityAdapter {
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a str,
    ) -> BoxFuture<'a, Result<Option<Community>, Fault>> {
        Box::pin(async move {
            let row: Option<CommunityRow> = sqlx::query_as(
                "SELECT id, owner_id, slug, name, is_public, version FROM communities \
                 WHERE slug = $1",
            )
            .bind(slug)
            .fetch_optional(&self.pool)
            .await
            .map_err(fault)?;
            row.map(CommunityRow::into_community).transpose()
        })
    }

    fn insert<'a>(
        &'a self,
        community: &'a Community,
    ) -> BoxFuture<'a, Result<CommunityInsertion, Fault>> {
        Box::pin(async move {
            let outcome = sqlx::query(
                "INSERT INTO communities (id, owner_id, slug, name, is_public, version) \
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(community.id().as_str())
            .bind(community.owner_id().as_str())
            .bind(community.slug().as_str())
            .bind(community.name().as_str())
            .bind(community.is_public())
            .bind(stored_version(community.version()))
            .execute(&self.pool)
            .await;
            match outcome {
                Ok(_) => Ok(CommunityInsertion::Inserted),
                // El índice del slug respondió: éxito del puerto (ERR-3).
                Err(sqlx::Error::Database(error)) if error.constraint() == Some(SLUG_KEY) => {
                    Ok(CommunityInsertion::SlugTaken)
                }
                // La clave primaria (un id repetido) o cualquier otra falla.
                Err(error) => Err(fault(error)),
            }
        })
    }

    /// Actualiza la comunidad con el mismo id, slug y versión, y sube la
    /// versión en 1, en un solo `UPDATE`: dos `save` de la misma versión no
    /// pueden ganar los dos (D26). Si no cambió ninguna fila, la fila dice
    /// por qué: sin fila, un id desconocido (`Fault`); con otro slug, una
    /// clave inmutable cambiada (`Fault`); si no, otra versión (`Stale`),
    /// porque la versión solo sube.
    fn save<'a>(&'a self, community: &'a Community) -> BoxFuture<'a, Result<CommunitySave, Fault>> {
        Box::pin(async move {
            let updated = sqlx::query(
                "UPDATE communities SET owner_id = $2, name = $3, is_public = $4, \
                 version = version + 1 \
                 WHERE id = $1 AND slug = $5 AND version = $6",
            )
            .bind(community.id().as_str())
            .bind(community.owner_id().as_str())
            .bind(community.name().as_str())
            .bind(community.is_public())
            .bind(community.slug().as_str())
            .bind(stored_version(community.version()))
            .execute(&self.pool)
            .await
            .map_err(fault)?
            .rows_affected();
            if updated > 0 {
                return Ok(CommunitySave::Saved);
            }
            match self.stored_slug(community.id()).await? {
                None => Err(Fault::new("save de una comunidad que no existe")),
                Some(slug) if slug != community.slug().as_str() => {
                    Err(Fault::new("save cambia el slug de una comunidad"))
                }
                Some(_) => Ok(CommunitySave::Stale),
            }
        })
    }
}
