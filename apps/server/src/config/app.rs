use crate::config::{error::ConfigError, jwt::JwtConfig, smtp, store::Store};
use iam_infrastructure_smtp::SmtpSettings;

#[derive(Debug)]
pub struct AppConfig {
    pub jwt: JwtConfig,
    /// Dónde persiste `iam` (`IAM_STORE`, `IAM_DATABASE_URL`).
    pub iam_store: Store,
    /// Dónde persiste `communities` (`COMMUNITIES_STORE`,
    /// `COMMUNITIES_DATABASE_URL`).
    pub communities_store: Store,
    /// El servidor SMTP que entrega los códigos de verificación (`SMTP_*`,
    /// D23). Su `Debug` no muestra la contraseña.
    pub smtp: SmtpSettings,
    /// `LOG_VERIFICATION_CODES`: writes each verification code to stderr.
    /// Only for development (`docker-compose.yml`); off when absent.
    pub log_verification_codes: bool,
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
        let smtp = smtp::from_vars(&var)?;
        let log_verification_codes = flag(&var, "LOG_VERIFICATION_CODES")?;
        Ok(Self {
            jwt,
            iam_store,
            communities_store,
            smtp,
            log_verification_codes,
        })
    }
}

/// `true` or `false`; absent or empty is `false`. Anything else is an error,
/// so a typo does not leave the flag off without notice.
fn flag(var: impl Fn(&str) -> Option<String>, name: &'static str) -> Result<bool, ConfigError> {
    match var(name).as_deref() {
        None | Some("") | Some("false") => Ok(false),
        Some("true") => Ok(true),
        Some(_) => Err(ConfigError::Invalid(name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(extra: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let mut pairs = vec![
            ("JWT_SECRET", "s3cr3t-that-must-never-be-logged-ok"),
            ("JWT_EXPIRATION_TIME", "60"),
            ("SMTP_HOST", "mailpit"),
            ("SMTP_PORT", "1025"),
            ("SMTP_FROM", "no-reply@example.com"),
            ("SMTP_TLS", "none"),
        ];
        pairs.extend_from_slice(extra);
        move |name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_string())
        }
    }

    /// `vars` with both stores in memory, plus `extra`.
    fn with_stores(extra: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> {
        let mut pairs = vec![("IAM_STORE", "memory"), ("COMMUNITIES_STORE", "memory")];
        pairs.extend_from_slice(extra);
        vars(&pairs)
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

    /// D23: sin la configuración SMTP, el servidor no arranca.
    #[test]
    fn requires_the_smtp_configuration() {
        let result = AppConfig::from_vars(|name| {
            (name != "SMTP_HOST")
                .then(|| with_stores(&[])(name))
                .flatten()
        });

        assert!(matches!(result, Err(ConfigError::Missing("SMTP_HOST"))));
    }

    #[test]
    fn verification_codes_are_not_logged_by_default() {
        let config = AppConfig::from_vars(with_stores(&[])).expect("valid configuration");

        assert!(!config.log_verification_codes);
    }

    #[test]
    fn verification_codes_are_logged_when_the_flag_is_true() {
        let config = AppConfig::from_vars(with_stores(&[("LOG_VERIFICATION_CODES", "true")]))
            .expect("valid configuration");

        assert!(config.log_verification_codes);
    }

    #[test]
    fn an_empty_or_false_flag_is_off() {
        for value in ["", "false"] {
            let config = AppConfig::from_vars(with_stores(&[("LOG_VERIFICATION_CODES", value)]))
                .expect("valid configuration");

            assert!(!config.log_verification_codes, "{value:?}");
        }
    }

    #[test]
    fn any_other_flag_value_is_invalid() {
        let result = AppConfig::from_vars(with_stores(&[("LOG_VERIFICATION_CODES", "yes")]));

        assert!(matches!(
            result,
            Err(ConfigError::Invalid("LOG_VERIFICATION_CODES"))
        ));
    }
}
