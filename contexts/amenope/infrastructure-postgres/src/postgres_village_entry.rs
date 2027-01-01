use crate::sql_fault::{fault, migration_fault};
use amenope_application::ports::outbound::{
    dtos::village_entry_payloads::{VillageEntryInsertion, VillageEntrySave},
    village_entry_repository::VillageEntryRepository,
};
use amenope_domain::model::village_entry::{
    VillageEntry, registrant_id::RegistrantId, village_id::VillageId, village_name::VillageName,
    village_slug::VillageSlug,
};
use kernel::{BoxFuture, Fault};
use sqlx::{
    FromRow, Row,
    postgres::{PgPool, PgPoolOptions, PgRow},
};

/// Nombre de la restricción única del slug (migraciones `create_communities` y
/// `rename_communities_to_village_entries`): su violación es `SlugTaken`;
/// cualquier otra, `Fault` (PER-3).
const SLUG_KEY: &str = "village_entries_slug_key";

/// Adaptador de `VillageEntryRepository` sobre PostgreSQL.
pub struct PostgresVillageEntryAdapter {
    pool: PgPool,
}

impl PostgresVillageEntryAdapter {
    /// Abre el pool y aplica las migraciones pendientes (embebidas en el
    /// binario). Un error aquí es de arranque: lo informa `main`.
    pub async fn connect(url: &str) -> Result<Self, Fault> {
        let pool = PgPoolOptions::new().connect(url).await.map_err(fault)?;
        sqlx::migrate!().run(&pool).await.map_err(migration_fault)?;
        Ok(Self { pool })
    }

    /// El slug guardado de la entrada, si existe. El slug nunca cambia y
    /// no hay bajas: lo que se lee aquí es lo que vio el `UPDATE` anterior.
    async fn stored_slug(&self, id: &VillageId) -> Result<Option<String>, Fault> {
        sqlx::query_scalar("SELECT slug FROM village_entries WHERE id = $1")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(fault)
    }
}

/// La fila, privada del adaptador: el modelo de persistencia no sale de aquí.
struct VillageEntryRow {
    id: String,
    registrant_id: String,
    slug: String,
    name: String,
    is_public: bool,
    version: i64,
}

impl FromRow<'_, PgRow> for VillageEntryRow {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            registrant_id: row.try_get("owner_id")?,
            slug: row.try_get("slug")?,
            name: row.try_get("name")?,
            is_public: row.try_get("is_public")?,
            version: row.try_get("version")?,
        })
    }
}

impl VillageEntryRow {
    /// Reconstituye el agregado (HEX-7). Un dato que ya no pasa su value
    /// object es un dato corrupto: árbol B, sin el valor en el mensaje (ERR-4).
    fn into_village_entry(self) -> Result<VillageEntry, Fault> {
        let registrant_id = self
            .registrant_id
            .parse::<RegistrantId>()
            .map_err(|_| Fault::new("dato corrupto: dueño persistido inválido"))?;
        let slug = VillageSlug::new(self.slug)
            .map_err(|_| Fault::new("dato corrupto: slug persistido inválido"))?;
        let name = VillageName::new(self.name)
            .map_err(|_| Fault::new("dato corrupto: nombre persistido inválido"))?;
        let version = u64::try_from(self.version)
            .map_err(|_| Fault::new("dato corrupto: versión persistida negativa"))?;
        Ok(VillageEntry::restore(
            VillageId::new(self.id),
            registrant_id,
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

impl VillageEntryRepository for PostgresVillageEntryAdapter {
    fn find_by_slug<'a>(
        &'a self,
        slug: &'a str,
    ) -> BoxFuture<'a, Result<Option<VillageEntry>, Fault>> {
        Box::pin(async move {
            let row: Option<VillageEntryRow> = sqlx::query_as(
                "SELECT id, owner_id, slug, name, is_public, version FROM village_entries \
                 WHERE slug = $1",
            )
            .bind(slug)
            .fetch_optional(&self.pool)
            .await
            .map_err(fault)?;
            row.map(VillageEntryRow::into_village_entry).transpose()
        })
    }

    fn insert<'a>(
        &'a self,
        village_entry: &'a VillageEntry,
    ) -> BoxFuture<'a, Result<VillageEntryInsertion, Fault>> {
        Box::pin(async move {
            let outcome = sqlx::query(
                "INSERT INTO village_entries (id, owner_id, slug, name, is_public, version) \
                 VALUES ($1, $2, $3, $4, $5, $6)",
            )
            .bind(village_entry.id().as_str())
            .bind(village_entry.registrant_id().as_str())
            .bind(village_entry.slug().as_str())
            .bind(village_entry.name().as_str())
            .bind(village_entry.is_public())
            .bind(stored_version(village_entry.version()))
            .execute(&self.pool)
            .await;
            match outcome {
                Ok(_) => Ok(VillageEntryInsertion::Inserted),
                // El índice del slug respondió: éxito del puerto (ERR-3).
                Err(sqlx::Error::Database(error)) if error.constraint() == Some(SLUG_KEY) => {
                    Ok(VillageEntryInsertion::SlugTaken)
                }
                // La clave primaria (un id repetido) o cualquier otra falla.
                Err(error) => Err(fault(error)),
            }
        })
    }

    /// Actualiza la entrada con el mismo id, slug y versión, y sube la
    /// versión en 1, en un solo `UPDATE`: dos `save` de la misma versión no
    /// pueden ganar los dos (D26). Si no cambió ninguna fila, la fila dice
    /// por qué: sin fila, un id desconocido (`Fault`); con otro slug, una
    /// clave inmutable cambiada (`Fault`); si no, otra versión (`Stale`),
    /// porque la versión solo sube.
    fn save<'a>(
        &'a self,
        village_entry: &'a VillageEntry,
    ) -> BoxFuture<'a, Result<VillageEntrySave, Fault>> {
        Box::pin(async move {
            let updated = sqlx::query(
                "UPDATE village_entries SET owner_id = $2, name = $3, is_public = $4, \
                 version = version + 1 \
                 WHERE id = $1 AND slug = $5 AND version = $6",
            )
            .bind(village_entry.id().as_str())
            .bind(village_entry.registrant_id().as_str())
            .bind(village_entry.name().as_str())
            .bind(village_entry.is_public())
            .bind(village_entry.slug().as_str())
            .bind(stored_version(village_entry.version()))
            .execute(&self.pool)
            .await
            .map_err(fault)?
            .rows_affected();
            if updated > 0 {
                return Ok(VillageEntrySave::Saved);
            }
            match self.stored_slug(village_entry.id()).await? {
                None => Err(Fault::new("save de una comunidad que no existe")),
                Some(slug) if slug != village_entry.slug().as_str() => {
                    Err(Fault::new("save cambia el slug de una comunidad"))
                }
                Some(_) => Ok(VillageEntrySave::Stale),
            }
        })
    }
}
