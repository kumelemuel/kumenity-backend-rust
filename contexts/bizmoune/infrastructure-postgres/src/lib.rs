//! Persistencia de `iam` en PostgreSQL (PER-4).

mod postgres_account;
mod sql_fault;

pub use postgres_account::PostgresAccountAdapter;
