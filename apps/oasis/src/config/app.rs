use crate::config::{
    access_token::AccessTokenConfig, error::ConfigError, outbox_key::OutboxKey,
    outbox_retention::OutboxRetention, rate_limit::RateLimitConfig, smtp, store::Store,
    verification_code::VerificationCodeKey,
};
use bizmoune_infrastructure_smtp::SmtpSettings;

#[derive(Debug)]
pub struct AppConfig {
    /// Los tokens de acceso (`OASIS_SIGNING_KEYS_DIR`,
    /// `OASIS_ACTIVE_SIGNING_KEY_ID`, `OASIS_ISSUER_URL`,
    /// `JWT_EXPIRATION_TIME`; D45). Su `Debug` solo muestra los `kid`.
    pub access_tokens: AccessTokenConfig,
    /// La clave HMAC de los códigos de verificación (`VERIFICATION_CODE_KEY`,
    /// D24). Su `Debug` no la muestra.
    pub verification_code_key: VerificationCodeKey,
    /// La clave que sella los códigos en el outbox de `bizmoune`
    /// (`IDENTITY_OUTBOX_KEY`, D48), distinta de `VERIFICATION_CODE_KEY`.
    /// Su `Debug` no la muestra.
    pub outbox_key: OutboxKey,
    /// Cuánto queda en el outbox de `bizmoune` un evento procesado antes de
    /// que la purga lo borre (`IDENTITY_OUTBOX_RETENTION_DAYS`, D48).
    pub outbox_retention: OutboxRetention,
    /// Dónde persiste `bizmoune` (`IDENTITY_STORE`, `IDENTITY_DATABASE_URL`).
    pub identity_store: Store,
    /// Dónde persiste `amenope` (`DIRECTORY_STORE`,
    /// `DIRECTORY_DATABASE_URL`).
    pub directory_store: Store,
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
        let access_tokens = AccessTokenConfig::from_vars(&var)?;
        let verification_code_key = VerificationCodeKey::from_vars(&var)?;
        let outbox_key = OutboxKey::from_vars(&var, &verification_code_key)?;
        let outbox_retention = OutboxRetention::from_vars(&var)?;
        let identity_store = Store::from_vars(&var, "IDENTITY_STORE", "IDENTITY_DATABASE_URL")?;
        let directory_store = Store::from_vars(&var, "DIRECTORY_STORE", "DIRECTORY_DATABASE_URL")?;
        let smtp = smtp::from_vars(&var)?;
        let rate_limits = RateLimitConfig::from_vars(&var)?;
        Ok(Self {
            access_tokens,
            verification_code_key,
            outbox_key,
            outbox_retention,
            identity_store,
            directory_store,
            smtp,
            rate_limits,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `kid` of `testdata/signing-keys/rsa-2048-a.pem` (RFC 7638).
    const KID_A: &str = "L-fbXMI9wAZayHw6feh0ILIjSW2VBQR7P4LD8bLloXA";
    /// The `kid` of `testdata/signing-keys/rsa-2048-b.pem`.
    const KID_B: &str = "oVxYwHTMlzsCy1C6vLIS_ED71BuB_3nAvEpn8hyPWSA";

    fn vars(extra: &[(&'static str, &'static str)]) -> impl Fn(&str) -> Option<String> + use<> {
        let mut pairs = vec![
            (
                "OASIS_SIGNING_KEYS_DIR",
                concat!(env!("CARGO_MANIFEST_DIR"), "/testdata/signing-keys"),
            ),
            ("OASIS_ACTIVE_SIGNING_KEY_ID", KID_A),
            ("OASIS_ISSUER_URL", "https://oasis.example"),
            ("JWT_EXPIRATION_TIME", "60"),
            (
                "VERIFICATION_CODE_KEY",
                "a-verification-code-key-of-32-bytes-or-more",
            ),
            (
                "IDENTITY_OUTBOX_KEY",
                "an-outbox-key-of-32-bytes-or-more-too",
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
        let mut pairs = vec![("IDENTITY_STORE", "memory"), ("DIRECTORY_STORE", "memory")];
        pairs.extend_from_slice(extra);
        vars(&pairs)
    }

    /// Una variable por contexto, sin valor por defecto (ADR 0001 y 0002).
    #[test]
    fn requires_a_store_per_context() {
        assert!(matches!(
            AppConfig::from_vars(vars(&[("DIRECTORY_STORE", "memory")])),
            Err(ConfigError::Missing("IDENTITY_STORE"))
        ));
        assert!(matches!(
            AppConfig::from_vars(vars(&[("IDENTITY_STORE", "memory")])),
            Err(ConfigError::Missing("DIRECTORY_STORE"))
        ));
    }

    #[test]
    fn each_context_reads_its_own_url() {
        let config = AppConfig::from_vars(vars(&[
            ("IDENTITY_STORE", "postgres"),
            ("IDENTITY_DATABASE_URL", "postgres://db/bizmoune"),
            ("DIRECTORY_STORE", "postgres"),
            ("DIRECTORY_DATABASE_URL", "postgres://db/amenope"),
        ]))
        .expect("configuración válida");

        assert!(matches!(
            config.identity_store,
            Store::Postgres { ref url } if url == "postgres://db/bizmoune"
        ));
        assert!(matches!(
            config.directory_store,
            Store::Postgres { ref url } if url == "postgres://db/amenope"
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

    /// D48: sin la clave del outbox, el servidor no arranca.
    #[test]
    fn requires_the_outbox_key() {
        let result = AppConfig::from_vars(|name| {
            (name != "IDENTITY_OUTBOX_KEY")
                .then(|| with_stores(&[])(name))
                .flatten()
        });

        assert!(matches!(
            result,
            Err(ConfigError::Missing("IDENTITY_OUTBOX_KEY"))
        ));
    }

    /// D48: la retención del outbox es opcional (7 días), y una inválida
    /// no deja arrancar.
    #[test]
    fn reads_the_outbox_retention() {
        let day = std::time::Duration::from_secs(24 * 60 * 60);
        let default = AppConfig::from_vars(with_stores(&[])).expect("configuración válida");
        let given = AppConfig::from_vars(with_stores(&[("IDENTITY_OUTBOX_RETENTION_DAYS", "30")]))
            .expect("configuración válida");
        let zero = AppConfig::from_vars(with_stores(&[("IDENTITY_OUTBOX_RETENTION_DAYS", "0")]));

        assert_eq!(default.outbox_retention.duration(), day * 7);
        assert_eq!(given.outbox_retention.duration(), day * 30);
        assert!(matches!(
            zero,
            Err(ConfigError::Invalid("IDENTITY_OUTBOX_RETENTION_DAYS"))
        ));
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

    #[test]
    fn reads_the_access_tokens() {
        let config = AppConfig::from_vars(with_stores(&[])).expect("valid configuration");

        assert_eq!(config.access_tokens.issuer, "https://oasis.example");
        let shown = format!("{:?}", config.access_tokens.keys);
        assert!(shown.contains(KID_A) && shown.contains(KID_B), "{shown}");
    }

    /// D45: without the active key, the server does not start.
    #[test]
    fn the_active_key_has_to_be_in_the_directory() {
        let result = AppConfig::from_vars(|name| {
            if name == "OASIS_ACTIVE_SIGNING_KEY_ID" {
                Some("a-kid-of-no-key".to_string())
            } else {
                with_stores(&[])(name)
            }
        });

        assert!(
            matches!(result, Err(ConfigError::ActiveSigningKeyMissing { .. })),
            "{result:?}"
        );
    }

    /// `JWT_SECRET` is gone: the server neither asks for it nor reads it.
    #[test]
    fn jwt_secret_is_not_read() {
        let asked = std::sync::Mutex::new(Vec::new());

        AppConfig::from_vars(|name| {
            asked.lock().expect("lock").push(name.to_string());
            with_stores(&[])(name)
        })
        .expect("valid configuration");

        let asked = asked.into_inner().expect("lock");
        assert!(!asked.iter().any(|name| name == "JWT_SECRET"), "{asked:?}");
    }

    #[test]
    fn debug_does_not_reveal_the_secrets() {
        let config = AppConfig::from_vars(with_stores(&[
            (
                "VERIFICATION_CODE_KEY",
                "s3cret-verification-code-key-never-logged",
            ),
            (
                "IDENTITY_OUTBOX_KEY",
                "s3cret-outbox-key-never-logged-either",
            ),
            ("SMTP_USERNAME", "mailer"),
            ("SMTP_PASSWORD", "s3cret-smtp-password"),
        ]))
        .expect("valid configuration");

        let shown = format!("{config:?}");

        assert!(!shown.contains("PRIVATE"), "{shown}");
        assert!(!shown.contains("s3cret-smtp-password"), "{shown}");
        assert!(!shown.contains("s3cret-verification-code-key"), "{shown}");
        assert!(!shown.contains("s3cret-outbox-key"), "{shown}");
        assert!(shown.contains(KID_A), "{shown}");
    }
}
