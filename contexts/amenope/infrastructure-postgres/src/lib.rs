//! Persistencia de `amenope` en PostgreSQL (PER-4).

mod postgres_village_entry;
mod sql_fault;

pub use postgres_village_entry::PostgresVillageEntryAdapter;
