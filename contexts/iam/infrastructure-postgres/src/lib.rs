//! Persistencia de `iam` en PostgreSQL (PER-4).

mod postgres_account;

pub use postgres_account::PostgresAccountAdapter;
