//! Persistencia de `communities` en PostgreSQL (PER-4).

mod postgres_community;
mod sql_fault;

pub use postgres_community::PostgresCommunityAdapter;
