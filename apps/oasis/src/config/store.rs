use crate::config::error::ConfigError;
use std::fmt;

/// Dónde persiste un contexto. `Debug` está escrito a mano para no mostrar la
/// URL: lleva la credencial de la base (ERR-4).
pub enum Store {
    Memory,
    Postgres { url: String },
}

impl fmt::Debug for Store {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Memory => f.write_str("Memory"),
            Self::Postgres { .. } => f
                .debug_struct("Postgres")
                .field("url", &"<redacted>")
                .finish(),
        }
    }
}

impl Store {
    /// Lee `store` (`memory` o `postgres`) y, con `postgres`, la URL de `url`.
    /// Las dos son obligatorias, sin valor por defecto: producción no termina
    /// en memoria sin que nadie lo note.
    pub(crate) fn from_vars(
        var: impl Fn(&str) -> Option<String>,
        store: &'static str,
        url: &'static str,
    ) -> Result<Self, ConfigError> {
        match var(store).as_deref() {
            None | Some("") => Err(ConfigError::Missing(store)),
            Some("memory") => Ok(Self::Memory),
            Some("postgres") => {
                let url = var(url)
                    .filter(|value| !value.trim().is_empty())
                    .ok_or(ConfigError::Missing(url))?;
                Ok(Self::Postgres { url })
            }
            Some(_) => Err(ConfigError::Invalid(store)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(vars: &[(&'static str, &'static str)]) -> Result<Store, ConfigError> {
        Store::from_vars(
            |name| {
                vars.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| (*value).to_string())
            },
            "CTX_STORE",
            "CTX_DATABASE_URL",
        )
    }

    #[test]
    fn the_store_is_required() {
        for vars in [&[][..], &[("CTX_STORE", "")][..]] {
            assert!(
                matches!(store(vars), Err(ConfigError::Missing("CTX_STORE"))),
                "{vars:?}"
            );
        }
    }

    #[test]
    fn an_unknown_store_is_invalid() {
        assert!(matches!(
            store(&[("CTX_STORE", "mongo")]),
            Err(ConfigError::Invalid("CTX_STORE"))
        ));
    }

    #[test]
    fn memory_needs_no_url() {
        assert!(matches!(
            store(&[("CTX_STORE", "memory")]),
            Ok(Store::Memory)
        ));
    }

    #[test]
    fn postgres_requires_its_url() {
        for vars in [
            &[("CTX_STORE", "postgres")][..],
            &[("CTX_STORE", "postgres"), ("CTX_DATABASE_URL", " ")][..],
        ] {
            assert!(
                matches!(store(vars), Err(ConfigError::Missing("CTX_DATABASE_URL"))),
                "{vars:?}"
            );
        }
    }

    #[test]
    fn postgres_takes_its_url() {
        let result = store(&[
            ("CTX_STORE", "postgres"),
            ("CTX_DATABASE_URL", "postgres://u:p@db/ctx"),
        ]);

        assert!(
            matches!(result, Ok(Store::Postgres { ref url }) if url == "postgres://u:p@db/ctx"),
            "{result:?}"
        );
    }

    /// ERR-4: la URL lleva la credencial.
    #[test]
    fn debug_does_not_show_the_url() {
        let store = Store::Postgres {
            url: "postgres://u:s3cret@db/ctx".into(),
        };

        let shown = format!("{store:?}");

        assert!(!shown.contains("s3cret"), "{shown}");
        assert!(shown.contains("Postgres"), "{shown}");
    }
}
