use crate::config::{error::ConfigError, jwt::JwtConfig, store::Store};

#[derive(Debug)]
pub struct AppConfig {
    pub jwt: JwtConfig,
    /// Dónde persiste `iam` (`IAM_STORE`, `IAM_DATABASE_URL`).
    pub iam_store: Store,
    /// Dónde persiste `communities` (`COMMUNITIES_STORE`,
    /// `COMMUNITIES_DATABASE_URL`).
    pub communities_store: Store,
}

impl AppConfig {
    pub fn load() -> Result<AppConfig, ConfigError> {
        dotenvy::dotenv().ok();
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// Lee la configuración con `var`, que devuelve el valor de una variable.
    pub(crate) fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let jwt = JwtConfig::from_vars(&var)?;
        let iam_store = Store::from_vars(&var, "IAM_STORE", "IAM_DATABASE_URL")?;
        let communities_store =
            Store::from_vars(&var, "COMMUNITIES_STORE", "COMMUNITIES_DATABASE_URL")?;
        Ok(Self {
            jwt,
            iam_store,
            communities_store,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(extra: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        let mut pairs = vec![
            ("JWT_SECRET", "s3cr3t-that-must-never-be-logged-ok"),
            ("JWT_EXPIRATION_TIME", "60"),
        ];
        pairs.extend_from_slice(extra);
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_string())
        }
    }

    /// Una variable por contexto, sin valor por defecto (ADR 0001 y 0002).
    #[test]
    fn requires_a_store_per_context() {
        assert!(matches!(
            AppConfig::from_vars(vars(&[("COMMUNITIES_STORE", "memory")])),
            Err(ConfigError::Missing("IAM_STORE"))
        ));
        assert!(matches!(
            AppConfig::from_vars(vars(&[("IAM_STORE", "memory")])),
            Err(ConfigError::Missing("COMMUNITIES_STORE"))
        ));
    }

    #[test]
    fn each_context_reads_its_own_url() {
        let config = AppConfig::from_vars(vars(&[
            ("IAM_STORE", "postgres"),
            ("IAM_DATABASE_URL", "postgres://db/iam"),
            ("COMMUNITIES_STORE", "postgres"),
            ("COMMUNITIES_DATABASE_URL", "postgres://db/communities"),
        ]))
        .expect("configuración válida");

        assert!(matches!(
            config.iam_store,
            Store::Postgres { ref url } if url == "postgres://db/iam"
        ));
        assert!(matches!(
            config.communities_store,
            Store::Postgres { ref url } if url == "postgres://db/communities"
        ));
    }
}
