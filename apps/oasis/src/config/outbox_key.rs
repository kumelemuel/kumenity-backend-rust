use crate::config::{error::ConfigError, verification_code::VerificationCodeKey};
use bizmoune_infrastructure::security::aes_gcm_verification_code_sealing::AesGcmVerificationCodeSealingAdapter;
use std::fmt;

/// Minimum length of `IDENTITY_OUTBOX_KEY`: the one the AES-GCM adapter asks,
/// so that `BizmouneAdapters::production` never gets a key it refuses.
const MIN_KEY_BYTES: usize = AesGcmVerificationCodeSealingAdapter::MIN_KEY_BYTES;

/// The key that seals the verification codes in the outbox of `bizmoune`
/// (`IDENTITY_OUTBOX_KEY`, D48): its own, never `VERIFICATION_CODE_KEY`.
/// `Debug` is written by hand so it does not show it (ERR-4).
pub struct OutboxKey(String);

impl fmt::Debug for OutboxKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("OutboxKey(<redacted>)")
    }
}

impl OutboxKey {
    /// A key of at least 32 bytes.
    pub fn new(key: String) -> Result<Self, ConfigError> {
        if key.len() < MIN_KEY_BYTES {
            return Err(ConfigError::Invalid("IDENTITY_OUTBOX_KEY"));
        }
        Ok(Self(key))
    }

    /// Reads the key with `var`, and refuses the one of the verification
    /// codes: a key has one use.
    pub(crate) fn from_vars(
        var: impl Fn(&str) -> Option<String>,
        code_key: &VerificationCodeKey,
    ) -> Result<Self, ConfigError> {
        let key = Self::new(
            var("IDENTITY_OUTBOX_KEY").ok_or(ConfigError::Missing("IDENTITY_OUTBOX_KEY"))?,
        )?;
        if key.as_bytes() == code_key.as_bytes() {
            return Err(ConfigError::Invalid("IDENTITY_OUTBOX_KEY"));
        }
        Ok(key)
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "una-clave-del-outbox-que-nunca-se-muestra";
    const CODE_KEY: &str = "una-clave-de-codigos-que-nunca-se-muestra";

    fn code_key() -> VerificationCodeKey {
        VerificationCodeKey::new(CODE_KEY.to_string()).expect("valid key")
    }

    fn only(value: Option<&'static str>) -> impl Fn(&str) -> Option<String> {
        move |name| {
            (name == "IDENTITY_OUTBOX_KEY")
                .then_some(value)
                .flatten()
                .map(str::to_string)
        }
    }

    #[test]
    fn reads_the_key() {
        let key = OutboxKey::from_vars(only(Some(KEY)), &code_key()).expect("valid key");

        assert_eq!(key.as_bytes(), KEY.as_bytes());
    }

    #[test]
    fn fails_when_the_key_is_missing() {
        assert!(matches!(
            OutboxKey::from_vars(only(None), &code_key()),
            Err(ConfigError::Missing("IDENTITY_OUTBOX_KEY"))
        ));
    }

    #[test]
    fn fails_when_the_key_is_shorter_than_32_bytes() {
        for short in ["", "x", "una-clave-de-31-bytes-exactos.."] {
            assert!(
                matches!(
                    OutboxKey::new(short.to_string()),
                    Err(ConfigError::Invalid("IDENTITY_OUTBOX_KEY"))
                ),
                "{} bytes",
                short.len()
            );
        }
        assert!(OutboxKey::new("x".repeat(32)).is_ok());
    }

    /// One key, one use: the same as `VERIFICATION_CODE_KEY` stops the start.
    #[test]
    fn fails_when_the_key_is_the_one_of_the_codes() {
        assert!(matches!(
            OutboxKey::from_vars(only(Some(CODE_KEY)), &code_key()),
            Err(ConfigError::Invalid("IDENTITY_OUTBOX_KEY"))
        ));
    }

    #[test]
    fn debug_does_not_reveal_the_key() {
        let shown = format!("{:?}", OutboxKey::new(KEY.to_string()).expect("valid"));

        assert!(!shown.contains(KEY), "{shown}");
        assert!(!shown.contains("una-clave"), "{shown}");
    }
}
