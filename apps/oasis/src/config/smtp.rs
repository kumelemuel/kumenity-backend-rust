use crate::config::error::ConfigError;
use bizmoune_infrastructure_smtp::{SmtpCredentials, SmtpSettings, SmtpTls};

/// Lee la configuración SMTP de la entrega del código (D23).
///
/// `SMTP_HOST`, `SMTP_PORT`, `SMTP_FROM` y `SMTP_TLS` (`none`, `starttls` o
/// `tls`) son obligatorias, sin valor por defecto: sin una, el servidor no
/// arranca. `SMTP_USERNAME` y `SMTP_PASSWORD` van juntas o ninguna.
pub(crate) fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<SmtpSettings, ConfigError> {
    let required = |name: &'static str| {
        var(name)
            .filter(|value| !value.trim().is_empty())
            .ok_or(ConfigError::Missing(name))
    };
    let host = required("SMTP_HOST")?;
    let port = required("SMTP_PORT")?
        .parse()
        .map_err(|_| ConfigError::Invalid("SMTP_PORT"))?;
    let from = required("SMTP_FROM")?;
    let tls = match required("SMTP_TLS")?.as_str() {
        "none" => SmtpTls::None,
        "starttls" => SmtpTls::StartTls,
        "tls" => SmtpTls::Tls,
        _ => return Err(ConfigError::Invalid("SMTP_TLS")),
    };
    let optional = |name: &str| var(name).filter(|value| !value.is_empty());
    let credentials = match (optional("SMTP_USERNAME"), optional("SMTP_PASSWORD")) {
        (None, None) => None,
        (Some(username), Some(password)) => Some(SmtpCredentials { username, password }),
        (Some(_), None) => return Err(ConfigError::Missing("SMTP_PASSWORD")),
        (None, Some(_)) => return Err(ConfigError::Missing("SMTP_USERNAME")),
    };
    Ok(SmtpSettings {
        host,
        port,
        from,
        credentials,
        tls,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bizmoune_infrastructure_smtp::SmtpTls;

    const PASSWORD: &str = "s3cret-smtp-password";

    fn complete() -> Vec<(&'static str, &'static str)> {
        vec![
            ("SMTP_HOST", "smtp.example.com"),
            ("SMTP_PORT", "587"),
            ("SMTP_FROM", "Kumenity <no-reply@example.com>"),
            ("SMTP_TLS", "starttls"),
        ]
    }

    fn read(pairs: &[(&'static str, &'static str)]) -> Result<SmtpSettings, ConfigError> {
        from_vars(|name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_string())
        })
    }

    fn without(name: &str) -> Vec<(&'static str, &'static str)> {
        complete().into_iter().filter(|(k, _)| *k != name).collect()
    }

    fn with(name: &'static str, value: &'static str) -> Vec<(&'static str, &'static str)> {
        let mut pairs = without(name);
        pairs.push((name, value));
        pairs
    }

    #[test]
    fn reads_a_complete_configuration_without_credentials() {
        let settings = read(&complete()).expect("configuración completa");

        assert_eq!(settings.host, "smtp.example.com");
        assert_eq!(settings.port, 587);
        assert_eq!(settings.from, "Kumenity <no-reply@example.com>");
        assert_eq!(settings.tls, SmtpTls::StartTls);
        assert!(settings.credentials.is_none());
    }

    /// Sin una de las cuatro, el servidor no arranca: no hay valores por
    /// defecto (como `VERIFICATION_CODE_KEY`).
    #[test]
    fn each_variable_is_required() {
        for name in ["SMTP_HOST", "SMTP_PORT", "SMTP_FROM", "SMTP_TLS"] {
            assert!(
                matches!(read(&without(name)), Err(ConfigError::Missing(missing)) if missing == name),
                "{name}"
            );
            assert!(
                matches!(read(&with(name, " ")), Err(ConfigError::Missing(missing)) if missing == name),
                "{name} en blanco"
            );
        }
    }

    #[test]
    fn reads_each_tls_mode() {
        for (value, tls) in [
            ("none", SmtpTls::None),
            ("starttls", SmtpTls::StartTls),
            ("tls", SmtpTls::Tls),
        ] {
            let settings = read(&with("SMTP_TLS", value)).expect("modo válido");

            assert_eq!(settings.tls, tls, "{value}");
        }
    }

    #[test]
    fn an_unknown_tls_mode_is_invalid() {
        assert!(matches!(
            read(&with("SMTP_TLS", "ssl")),
            Err(ConfigError::Invalid("SMTP_TLS"))
        ));
    }

    #[test]
    fn the_port_is_a_number_of_16_bits() {
        for value in ["smtp", "70000", "-1"] {
            assert!(
                matches!(
                    read(&with("SMTP_PORT", value)),
                    Err(ConfigError::Invalid("SMTP_PORT"))
                ),
                "{value}"
            );
        }
    }

    #[test]
    fn reads_the_credentials_as_a_pair() {
        let mut pairs = complete();
        pairs.extend([("SMTP_USERNAME", "mailer"), ("SMTP_PASSWORD", PASSWORD)]);

        let credentials = read(&pairs)
            .expect("configuración completa")
            .credentials
            .expect("con credenciales");

        assert_eq!(credentials.username, "mailer");
        assert_eq!(credentials.password, PASSWORD);
    }

    /// Un usuario sin contraseña, o al revés, es una configuración a medias.
    #[test]
    fn half_a_pair_of_credentials_is_missing_the_other_half() {
        let mut only_user = complete();
        only_user.push(("SMTP_USERNAME", "mailer"));
        let mut only_password = complete();
        only_password.push(("SMTP_PASSWORD", PASSWORD));

        assert!(matches!(
            read(&only_user),
            Err(ConfigError::Missing("SMTP_PASSWORD"))
        ));
        assert!(matches!(
            read(&only_password),
            Err(ConfigError::Missing("SMTP_USERNAME"))
        ));
    }
}
