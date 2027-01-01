use crate::config::{
    error::ConfigError, jwt::JwtConfig, rate_limit::RateLimitConfig, smtp, store::Store,
    verification_code::VerificationCodeKey,
};
use bizmoune_infrastructure_smtp::SmtpSettings;

#[derive(Debug)]
pub struct AppConfig {
    pub jwt: JwtConfig,
    /// La clave HMAC de los códigos de verificación (`VERIFICATION_CODE_KEY`,
    /// D24), distinta de `JWT_SECRET`. Su `Debug` no la muestra.
    pub verification_code_key: VerificationCodeKey,
    /// Dónde persiste `bizmoune` (`IDENTITY_STORE`, `IDENTITY_DATABASE_URL`).
    pub identity_store: Store,
    /// Dónde persiste `communities` (`COMMUNITIES_STORE`,
    /// `COMMUNITIES_DATABASE_URL`).
    pub communities_store: Store,
    /// El servidor SMTP que entrega los códigos de verificación (`SMTP_*`,
    /// D23). Su `Debug` no muestra la contraseña.
    pub smtp: SmtpSettings,
    /// Los límites de frecuencia y de dónde sale la IP (`RATE_LIMIT_*`, D30, D31).
    pub rate_limits: RateLimitConfig,
}

impl AppConfig {
    pub fn load() -> Result<AppConfig, ConfigError> {
        dotenvy::dotenv().ok();
        Self::from_vars(|name| std::env::var(name).ok())
    }

    /// Lee la configuración con `var`, que devuelve el valor de una variable.
    pub(crate) fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let jwt = JwtConfig::from_vars(&var)?;
        let verification_code_key = VerificationCodeKey::from_vars(&var)?;
        let identity_store = Store::from_vars(&var, "IDENTITY_STORE", "IDENTITY_DATABASE_URL")?;
        let communities_store =
            Store::from_vars(&var, "COMMUNITIES_STORE", "COMMUNITIES_DATABASE_URL")?;
        let smtp = smtp::from_vars(&var)?;
        let rate_limits = RateLimitConfig::from_vars(&var)?;
        Ok(Self {
            jwt,
            verification_code_key,
            identity_store,
            communities_store,
            smtp,
            rate_limits,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(extra: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let mut pairs = vec![
            ("JWT_SECRET", "s3cr3t-that-must-never-be-logged-ok"),
            ("JWT_EXPIRATION_TIME", "60"),
            (
                "VERIFICATION_CODE_KEY",
                "a-verification-code-key-of-32-bytes-or-more",
            ),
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
        let mut pairs = vec![
            ("IDENTITY_STORE", "memory"),
            ("COMMUNITIES_STORE", "memory"),
        ];
        pairs.extend_from_slice(extra);
        vars(&pairs)
    }

    /// Una variable por contexto, sin valor por defecto (ADR 0001 y 0002).
    #[test]
    fn requires_a_store_per_context() {
        assert!(matches!(
            AppConfig::from_vars(vars(&[("COMMUNITIES_STORE", "memory")])),
            Err(ConfigError::Missing("IDENTITY_STORE"))
        ));
        assert!(matches!(
            AppConfig::from_vars(vars(&[("IDENTITY_STORE", "memory")])),
            Err(ConfigError::Missing("COMMUNITIES_STORE"))
        ));
    }

    #[test]
    fn each_context_reads_its_own_url() {
        let config = AppConfig::from_vars(vars(&[
            ("IDENTITY_STORE", "postgres"),
            ("IDENTITY_DATABASE_URL", "postgres://db/bizmoune"),
            ("COMMUNITIES_STORE", "postgres"),
            ("COMMUNITIES_DATABASE_URL", "postgres://db/communities"),
        ]))
        .expect("configuración válida");

        assert!(matches!(
            config.identity_store,
            Store::Postgres { ref url } if url == "postgres://db/bizmoune"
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

    /// D24: sin la clave de los códigos, el servidor no arranca.
    #[test]
    fn requires_the_verification_code_key() {
        let result = AppConfig::from_vars(|name| {
            (name != "VERIFICATION_CODE_KEY")
                .then(|| with_stores(&[])(name))
                .flatten()
        });

        assert!(matches!(
            result,
            Err(ConfigError::Missing("VERIFICATION_CODE_KEY"))
        ));
    }

    #[test]
    fn a_short_verification_code_key_stops_the_start() {
        let result = AppConfig::from_vars(|name| {
            if name == "VERIFICATION_CODE_KEY" {
                Some("short-key".to_string())
            } else {
                with_stores(&[])(name)
            }
        });

        assert!(matches!(
            result,
            Err(ConfigError::Invalid("VERIFICATION_CODE_KEY"))
        ));
    }

    #[test]
    fn reads_the_rate_limits() {
        let config = AppConfig::from_vars(with_stores(&[("RATE_LIMIT_TRUSTED_PROXY_HOPS", "1")]))
            .expect("valid configuration");

        assert_eq!(
            config.rate_limits.client_ip,
            edge_http::ClientIpSource::forwarded_for(1)
        );
    }

    #[test]
    fn an_invalid_rate_limit_stops_the_start() {
        let result =
            AppConfig::from_vars(with_stores(&[("RATE_LIMIT_RESEND_PER_IP_PER_HOUR", "0")]));

        assert!(matches!(
            result,
            Err(ConfigError::Invalid("RATE_LIMIT_RESEND_PER_IP_PER_HOUR"))
        ));
    }
}
