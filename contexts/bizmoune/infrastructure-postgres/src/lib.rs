//! Persistencia de `bizmoune` en PostgreSQL (PER-4).

mod postgres_account;
mod sql_fault;

pub use postgres_account::{PostgresAccountAdapter, PostgresAccountOutboxAdapter};
