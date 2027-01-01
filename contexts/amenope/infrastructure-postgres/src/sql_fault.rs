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
/// el `DETAIL`.
///
/// Fuera de los errores de la base, la lista de los que se guardan enteros es
/// cerrada: los de conexión, pool y esquema, que no llevan filas (revisado
/// contra sqlx 0.8.6). De los demás (decodificación, codificación, los del
/// driver y cualquier variante nueva) queda solo el nombre: su fuente puede
/// citar un valor, por ejemplo el fragmento de un JSON que no se pudo leer.
pub(crate) fn fault(error: sqlx::Error) -> Fault {
    use sqlx::Error as E;
    match error {
        E::Database(error) => Fault::new(DatabaseFault {
            sqlstate: error.code().map(|code| code.into_owned()),
            constraint: error.constraint().map(str::to_owned),
            table: error.table().map(str::to_owned),
        }),
        E::Migrate(error) => migration_fault(*error),
        error @ (E::Configuration(_)
        | E::Io(_)
        | E::Tls(_)
        | E::Protocol(_)
        | E::RowNotFound
        | E::TypeNotFound { .. }
        | E::ColumnIndexOutOfBounds { .. }
        | E::ColumnNotFound(_)
        | E::PoolTimedOut
        | E::PoolClosed
        | E::WorkerCrashed
        | E::InvalidSavePointStatement
        | E::BeginFailed) => Fault::new(error),
        // El nombre de la columna es del esquema, no un dato.
        E::ColumnDecode { index, .. } => {
            Fault::new(format!("sqlx: no se pudo decodificar la columna {index}"))
        }
        E::Encode(_) => Fault::new("sqlx: no se pudo codificar un parámetro"),
        E::Decode(_) => Fault::new("sqlx: no se pudo decodificar un valor"),
        E::AnyDriverError(_) => Fault::new("sqlx: error del driver"),
        E::InvalidArgument(_) => Fault::new("sqlx: argumento inválido"),
        _ => Fault::new("sqlx: error sin clasificar"),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Lo que se puede leer de un `Fault`: los `Display` y `Debug`, y la cadena
    /// de causas que imprime el `FaultReporter`.
    fn every_text(fault: &Fault) -> Vec<String> {
        let mut texts = vec![fault.to_string(), format!("{fault:?}")];
        let mut link: Option<&(dyn Error + 'static)> = Some(fault.detail());
        while let Some(error) = link {
            texts.push(error.to_string());
            texts.push(format!("{error:?}"));
            link = error.source();
        }
        texts
    }

    fn quoting_a_value() -> Box<dyn Error + Send + Sync> {
        "no se pudo decodificar «valor-secreto»".into()
    }

    #[test]
    fn errors_whose_source_may_quote_a_value_keep_only_their_variant() {
        let errors = [
            sqlx::Error::ColumnDecode {
                index: "\"email\"".into(),
                source: quoting_a_value(),
            },
            sqlx::Error::Decode(quoting_a_value()),
            sqlx::Error::Encode(quoting_a_value()),
            sqlx::Error::AnyDriverError(quoting_a_value()),
            sqlx::Error::InvalidArgument("valor-secreto".into()),
        ];

        for error in errors {
            let fault = fault(error);
            for text in every_text(&fault) {
                assert!(!text.contains("valor-secreto"), "{text}");
            }
        }
    }

    #[test]
    fn a_column_decode_error_keeps_the_column_name() {
        let fault = fault(sqlx::Error::ColumnDecode {
            index: "\"email\"".into(),
            source: quoting_a_value(),
        });

        assert!(fault.detail().to_string().contains("email"));
    }

    #[test]
    fn errors_without_row_data_keep_their_detail() {
        let fault = fault(sqlx::Error::Protocol("handshake inesperado".into()));

        assert!(fault.detail().to_string().contains("handshake inesperado"));
    }
}
