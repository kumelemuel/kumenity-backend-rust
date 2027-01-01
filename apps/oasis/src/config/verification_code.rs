use crate::config::error::ConfigError;
use bizmoune_infrastructure::security::hmac_verification_code_hashing::HmacVerificationCodeHashingAdapter;
use std::fmt;

/// Minimum length of `VERIFICATION_CODE_KEY`: the one the HMAC adapter asks,
/// so that `BizmouneAdapters::production` never gets a key it refuses.
const MIN_KEY_BYTES: usize = HmacVerificationCodeHashingAdapter::MIN_KEY_BYTES;

/// The HMAC key of the verification codes (`VERIFICATION_CODE_KEY`, D24):
/// its own, used for nothing else. `Debug` está escrito a mano para no mostrarla
/// (ERR-4).
pub struct VerificationCodeKey(String);

impl fmt::Debug for VerificationCodeKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VerificationCodeKey(<redacted>)")
    }
}

impl VerificationCodeKey {
    /// A key of at least 32 bytes; a shorter one lets the digests be
    /// computed for the million possible codes (D24).
    pub fn new(key: String) -> Result<Self, ConfigError> {
        if key.len() < MIN_KEY_BYTES {
            return Err(ConfigError::Invalid("VERIFICATION_CODE_KEY"));
        }
        Ok(Self(key))
    }

    /// Lee la clave con `var`, que devuelve el valor de una variable.
    pub(crate) fn from_vars(var: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        Self::new(
            var("VERIFICATION_CODE_KEY").ok_or(ConfigError::Missing("VERIFICATION_CODE_KEY"))?,
        )
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "una-clave-de-codigos-que-nunca-se-muestra";

    fn only(value: Option<&'static str>) -> impl Fn(&str) -> Option<String> {
        move |name| {
            (name == "VERIFICATION_CODE_KEY")
                .then_some(value)
                .flatten()
                .map(str::to_string)
        }
    }

    #[test]
    fn reads_the_key() {
        let key = VerificationCodeKey::from_vars(only(Some(KEY))).expect("valid key");

        assert_eq!(key.as_bytes(), KEY.as_bytes());
    }

    #[test]
    fn fails_when_the_key_is_missing() {
        assert!(matches!(
            VerificationCodeKey::from_vars(only(None)),
            Err(ConfigError::Missing("VERIFICATION_CODE_KEY"))
        ));
    }

    #[test]
    fn fails_when_the_key_is_empty_or_shorter_than_32_bytes() {
        for short in ["", "x", "una-clave-de-31-bytes-exactos.."] {
            assert!(
                matches!(
                    VerificationCodeKey::new(short.to_string()),
                    Err(ConfigError::Invalid("VERIFICATION_CODE_KEY"))
                ),
                "{} bytes",
                short.len()
            );
        }
    }

    #[test]
    fn accepts_a_key_of_exactly_32_bytes() {
        assert!(VerificationCodeKey::new("x".repeat(32)).is_ok());
    }

    #[test]
    fn debug_does_not_reveal_the_key() {
        let shown = format!(
            "{:?}",
            VerificationCodeKey::new(KEY.to_string()).expect("valid")
        );

        assert!(!shown.contains(KEY), "{shown}");
        assert!(!shown.contains("una-clave"), "{shown}");
    }
}
