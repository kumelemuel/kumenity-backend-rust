use crate::config::error::ConfigError;
use edge_http::{ClientIpSource, RateLimit};
use iam_api::resend_verification_code::ResendVerificationCodeLimits;
use std::num::{NonZeroU32, NonZeroUsize};

/// Los límites de frecuencia (D31) y de dónde sale la IP del cliente.
///
/// Cada umbral es opcional y vale lo de D31 si falta o está vacío. Las
/// ventanas son fijas (por minuto, por hora): se configura cuántos intentos
/// caben en cada una. Un umbral de 0 es inválido: cerraría el endpoint.
///
/// | Variable | D31 |
/// |---|---|
/// | `RATE_LIMIT_RESEND_PER_IP_PER_HOUR` | 10 |
/// | `RATE_LIMIT_RESEND_PER_ACCOUNT_PER_MINUTE` | 1 |
/// | `RATE_LIMIT_RESEND_PER_ACCOUNT_PER_HOUR` | 5 |
///
/// `RATE_LIMIT_TRUSTED_PROXY_HOPS`: cuántos proxies de confianza escriben
/// `X-Forwarded-For` delante del servidor. 0 por defecto: la IP es la de la
/// conexión y la cabecera se ignora, hasta que se elija el destino del
/// despliegue.
///
/// `RATE_LIMIT_MAX_ENTRIES`: cuántas claves guarda el limitador en memoria
/// (100000 por defecto). Al llegar al tope, una clave nueva falla cerrado: el
/// 500 de `unexpected`, como un limitador que no responde. 0 es inválido.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitConfig {
    pub resend: ResendVerificationCodeLimits,
    pub client_ip: ClientIpSource,
    pub max_entries: NonZeroUsize,
}

/// The values of D31.
const RESEND_PER_IP_PER_HOUR: NonZeroU32 = NonZeroU32::new(10).expect("invariante: 10 > 0");
const RESEND_PER_ACCOUNT_PER_MINUTE: NonZeroU32 = NonZeroU32::MIN;
const RESEND_PER_ACCOUNT_PER_HOUR: NonZeroU32 = NonZeroU32::new(5).expect("invariante: 5 > 0");

/// Keys of the in-memory limiter: at about 100 bytes each, some 10 MB.
const MAX_ENTRIES: NonZeroUsize = NonZeroUsize::new(100_000).expect("invariante: 100000 > 0");

impl Default for RateLimitConfig {
    /// Los valores de D31, con la IP de la conexión.
    fn default() -> Self {
        Self {
            resend: ResendVerificationCodeLimits {
                per_ip: RateLimit::per_hour(RESEND_PER_IP_PER_HOUR),
                per_account_per_minute: RateLimit::per_minute(RESEND_PER_ACCOUNT_PER_MINUTE),
                per_account_per_hour: RateLimit::per_hour(RESEND_PER_ACCOUNT_PER_HOUR),
            },
            client_ip: ClientIpSource::connection(),
            max_entries: MAX_ENTRIES,
        }
    }
}

impl RateLimitConfig {
    /// Lee la configuración con `var`, que devuelve el valor de una variable.
    pub(crate) fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let present = |name: &str| var(name).filter(|value| !value.trim().is_empty());
        let threshold = |name: &'static str, default: NonZeroU32| match present(name) {
            None => Ok(default),
            Some(value) => value
                .trim()
                .parse::<NonZeroU32>()
                .map_err(|_| ConfigError::Invalid(name)),
        };
        let hops = match present("RATE_LIMIT_TRUSTED_PROXY_HOPS") {
            None => 0,
            Some(value) => value
                .trim()
                .parse::<usize>()
                .map_err(|_| ConfigError::Invalid("RATE_LIMIT_TRUSTED_PROXY_HOPS"))?,
        };
        Ok(Self {
            resend: ResendVerificationCodeLimits {
                per_ip: RateLimit::per_hour(threshold(
                    "RATE_LIMIT_RESEND_PER_IP_PER_HOUR",
                    RESEND_PER_IP_PER_HOUR,
                )?),
                per_account_per_minute: RateLimit::per_minute(threshold(
                    "RATE_LIMIT_RESEND_PER_ACCOUNT_PER_MINUTE",
                    RESEND_PER_ACCOUNT_PER_MINUTE,
                )?),
                per_account_per_hour: RateLimit::per_hour(threshold(
                    "RATE_LIMIT_RESEND_PER_ACCOUNT_PER_HOUR",
                    RESEND_PER_ACCOUNT_PER_HOUR,
                )?),
            },
            client_ip: ClientIpSource::forwarded_for(hops),
            max_entries: match present("RATE_LIMIT_MAX_ENTRIES") {
                None => MAX_ENTRIES,
                Some(value) => value
                    .trim()
                    .parse::<NonZeroUsize>()
                    .map_err(|_| ConfigError::Invalid("RATE_LIMIT_MAX_ENTRIES"))?,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(pairs: &[(&'static str, &'static str)]) -> Result<RateLimitConfig, ConfigError> {
        RateLimitConfig::from_vars(|name| {
            pairs
                .iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| (*v).to_string())
        })
    }

    fn max(n: u32) -> NonZeroU32 {
        NonZeroU32::new(n).expect("invariante: límite de prueba > 0")
    }

    #[test]
    fn the_defaults_are_the_values_of_d31_and_the_connection_ip() {
        let config = RateLimitConfig::default();

        assert_eq!(config.resend.per_ip, RateLimit::per_hour(max(10)));
        assert_eq!(
            config.resend.per_account_per_minute,
            RateLimit::per_minute(max(1))
        );
        assert_eq!(
            config.resend.per_account_per_hour,
            RateLimit::per_hour(max(5))
        );
        assert_eq!(config.client_ip, ClientIpSource::connection());
        assert_eq!(config.max_entries.get(), 100_000);
    }

    #[test]
    fn absent_or_empty_variables_take_the_defaults() {
        assert_eq!(read(&[]).expect("válida"), RateLimitConfig::default());
        assert_eq!(
            read(&[
                ("RATE_LIMIT_RESEND_PER_IP_PER_HOUR", ""),
                ("RATE_LIMIT_TRUSTED_PROXY_HOPS", ""),
            ])
            .expect("válida"),
            RateLimitConfig::default()
        );
    }

    #[test]
    fn reads_each_threshold_and_the_proxy_hops() {
        let config = read(&[
            ("RATE_LIMIT_RESEND_PER_IP_PER_HOUR", "30"),
            ("RATE_LIMIT_RESEND_PER_ACCOUNT_PER_MINUTE", "2"),
            ("RATE_LIMIT_RESEND_PER_ACCOUNT_PER_HOUR", "8"),
            ("RATE_LIMIT_TRUSTED_PROXY_HOPS", "1"),
        ])
        .expect("válida");

        assert_eq!(config.resend.per_ip, RateLimit::per_hour(max(30)));
        assert_eq!(
            config.resend.per_account_per_minute,
            RateLimit::per_minute(max(2))
        );
        assert_eq!(
            config.resend.per_account_per_hour,
            RateLimit::per_hour(max(8))
        );
        assert_eq!(config.client_ip, ClientIpSource::forwarded_for(1));
    }

    #[test]
    fn a_threshold_of_zero_or_not_a_number_is_invalid() {
        for name in [
            "RATE_LIMIT_RESEND_PER_IP_PER_HOUR",
            "RATE_LIMIT_RESEND_PER_ACCOUNT_PER_MINUTE",
            "RATE_LIMIT_RESEND_PER_ACCOUNT_PER_HOUR",
        ] {
            for value in ["0", "ten", "-1"] {
                assert!(
                    matches!(read(&[(name, value)]), Err(ConfigError::Invalid(n)) if n == name),
                    "{name}={value}"
                );
            }
        }
    }

    /// 0 hops is valid (the header is ignored); not a number is not.
    #[test]
    fn proxy_hops_accept_zero_and_reject_not_a_number() {
        assert_eq!(
            read(&[("RATE_LIMIT_TRUSTED_PROXY_HOPS", "0")])
                .expect("válida")
                .client_ip,
            ClientIpSource::connection()
        );
        assert!(matches!(
            read(&[("RATE_LIMIT_TRUSTED_PROXY_HOPS", "one")]),
            Err(ConfigError::Invalid("RATE_LIMIT_TRUSTED_PROXY_HOPS"))
        ));
    }

    #[test]
    fn reads_the_max_entries() {
        let config = read(&[("RATE_LIMIT_MAX_ENTRIES", "500")]).expect("válida");

        assert_eq!(config.max_entries.get(), 500);
    }

    #[test]
    fn max_entries_of_zero_or_not_a_number_is_invalid() {
        for value in ["0", "many", "-1"] {
            assert!(
                matches!(
                    read(&[("RATE_LIMIT_MAX_ENTRIES", value)]),
                    Err(ConfigError::Invalid("RATE_LIMIT_MAX_ENTRIES"))
                ),
                "{value}"
            );
        }
    }
}
