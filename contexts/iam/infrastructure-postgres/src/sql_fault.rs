//! Los errores de sqlx, traducidos a `Fault` sin datos de filas (ERR-4).

use kernel::Fault;
use std::{error::Error, fmt};

/// Un error de la base, reducido a lo que no es un dato: el SQLSTATE, la
/// restricción y la tabla. Deja afuera el `DETAIL`, que lleva la fila
/// («Key (id)=(…)», «Failing row contains (…)»), y el mensaje, que puede
/// citar un valor («invalid input syntax for type integer: "…"»).
#[derive(Debug)]
struct DatabaseFault {
    sqlstate: Option<String>,
    constraint: Option<String>,
    table: Option<String>,
}

impl fmt::Display for DatabaseFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let or_dash = |value: &Option<String>| value.clone().unwrap_or_else(|| "-".into());
        write!(
            f,
            "error de PostgreSQL: SQLSTATE {}, restricción {}, tabla {}",
            or_dash(&self.sqlstate),
            or_dash(&self.constraint),
            or_dash(&self.table),
        )
    }
}

impl Error for DatabaseFault {}

/// Todo error de sqlx de este crate pasa por aquí, nunca por `?` directo: el
/// `From` de `Fault` guardaría el `sqlx::Error` entero, y su `Debug` imprime
/// el `DETAIL`. Los errores que no vienen de la base (conexión, pool,
/// decodificación) no llevan filas y se guardan como están.
pub(crate) fn fault(error: sqlx::Error) -> Fault {
    match error {
        sqlx::Error::Database(error) => Fault::new(DatabaseFault {
            sqlstate: error.code().map(|code| code.into_owned()),
            constraint: error.constraint().map(str::to_owned),
            table: error.table().map(str::to_owned),
        }),
        other => Fault::new(other),
    }
}

/// Lo mismo para las migraciones: una que falla en la base puede llevar una
/// fila en el `DETAIL`, por ejemplo al rellenar una columna nueva.
pub(crate) fn migration_fault(error: sqlx::migrate::MigrateError) -> Fault {
    use sqlx::migrate::MigrateError;
    match error {
        MigrateError::Execute(error) => fault(error),
        MigrateError::ExecuteMigration(error, version) => {
            Fault::new(format!("migración {version}: {}", fault(error).detail()))
        }
        other => Fault::new(other),
    }
}
