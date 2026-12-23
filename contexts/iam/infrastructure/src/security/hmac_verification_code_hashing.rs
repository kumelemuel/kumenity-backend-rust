use hmac::{Hmac, Mac};
use iam_application::ports::outbound::verification_code_hashing_service::VerificationCodeHashingService;
use iam_domain::model::account::{code_digest::CodeDigest, code_validation::CodeValidation};
use kernel::{BoxFuture, Fault};
use sha2::Sha256;
use std::{fmt, future::ready};

/// Prefix of every message: a digest of this use never matches one of
/// another use of the same key.
const DOMAIN: &[u8] = b"kumenity:iam:verification-code:v1:";

/// `VerificationCodeHashingService` with HMAC-SHA256 and its own key (D24),
/// never `JWT_SECRET`: the digest of a code, without the key, cannot be
/// checked against the million possible codes.
///
/// `Debug` hides the key, and no `Fault` carries it (ERR-4).
pub struct HmacVerificationCodeHashingAdapter {
    /// The keyed state, ready to be cloned for each code.
    keyed: Hmac<Sha256>,
}

impl HmacVerificationCodeHashingAdapter {
    /// Bytes a key needs at least: the output of SHA-256.
    pub const MIN_KEY_BYTES: usize = 32;

    /// Fails with a key shorter than `MIN_KEY_BYTES`, without the key in the
    /// `Fault`: the configuration should not have let it through.
    pub fn new(key: &[u8]) -> Result<Self, Fault> {
        if key.len() < Self::MIN_KEY_BYTES {
            return Err(Fault::new(format!(
                "hmac: la clave del código de verificación tiene menos de {} bytes",
                Self::MIN_KEY_BYTES
            )));
        }
        let keyed = Hmac::<Sha256>::new_from_slice(key)
            .expect("invariante: HMAC admite una clave de cualquier largo");
        Ok(Self { keyed })
    }

    fn digest(&self, code: &CodeValidation) -> CodeDigest {
        let mut mac = self.keyed.clone();
        mac.update(DOMAIN);
        mac.update(code.value().to_string().as_bytes());
        CodeDigest::new(mac.finalize().into_bytes().into())
    }
}

impl fmt::Debug for HmacVerificationCodeHashingAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("HmacVerificationCodeHashingAdapter { key: <oculto> }")
    }
}

impl VerificationCodeHashingService for HmacVerificationCodeHashingAdapter {
    fn hash<'a>(&'a self, code: &'a CodeValidation) -> BoxFuture<'a, Result<CodeDigest, Fault>> {
        // Microseconds of CPU: computed inline (RS-3 asks for the blocking
        // pool only for costly work, like Argon2).
        Box::pin(ready(Ok(self.digest(code))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iam_application::{testing::block_on, verification_code_hashing_service_contract};

    const KEY: &str = "una-clave-de-prueba-de-32-bytes-o-mas";
    const OTHER_KEY: &str = "otra-clave-de-prueba-de-32-bytes-o-mas";

    fn adapter(key: &str) -> HmacVerificationCodeHashingAdapter {
        HmacVerificationCodeHashingAdapter::new(key.as_bytes())
            .expect("invariante: clave de prueba de 32 bytes o más")
    }

    fn hash(adapter: &HmacVerificationCodeHashingAdapter, code: u32) -> CodeDigest {
        block_on(
            adapter.hash(&CodeValidation::new(code).expect("invariante: código de prueba válido")),
        )
        .expect("el adaptador sano no falla")
    }

    verification_code_hashing_service_contract! {
        new_service: adapter(KEY),
        run: block_on,
    }

    #[test]
    fn the_same_code_gives_the_same_digest_in_another_instance_with_the_key() {
        assert_eq!(hash(&adapter(KEY), 123_456), hash(&adapter(KEY), 123_456));
    }

    /// D24: without the key, the digest of a code cannot be computed.
    #[test]
    fn another_key_gives_another_digest() {
        assert_ne!(
            hash(&adapter(KEY), 123_456),
            hash(&adapter(OTHER_KEY), 123_456)
        );
    }

    /// It is HMAC-SHA256 of the prefix and the code in decimal: the digest of
    /// a known key and code, computed apart (`openssl dgst -sha256 -hmac`).
    #[test]
    fn is_hmac_sha256_of_the_prefixed_code() {
        let digest = hash(&adapter(KEY), 123_456);

        assert_eq!(
            hex(digest.as_bytes()),
            "b65aea15532e70a1d4f12ffc4c8985a61ba372179f4cc890ab5bde5704822438",
            "HMAC-SHA256(\"{KEY}\", \"kumenity:iam:verification-code:v1:123456\")"
        );
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|byte| format!("{byte:02x}")).collect()
    }

    #[test]
    fn a_key_shorter_than_32_bytes_is_a_fault_without_the_key() {
        let short = "clave-corta-de-31-bytes-exactos";
        assert_eq!(short.len(), 31);

        let fault = HmacVerificationCodeHashingAdapter::new(short.as_bytes())
            .expect_err("una clave corta no se acepta");

        assert!(!fault.detail().to_string().contains(short), "{fault:?}");
        assert!(!format!("{fault:?}").contains(short), "{fault:?}");
        assert!(!format!("{fault}").contains(short), "{fault}");
    }

    #[test]
    fn accepts_a_key_of_exactly_32_bytes() {
        assert!(HmacVerificationCodeHashingAdapter::new(&[7; 32]).is_ok());
    }

    #[test]
    fn debug_does_not_reveal_the_key() {
        let shown = format!("{:?}", adapter(KEY));

        assert!(!shown.contains(KEY), "{shown}");
        assert!(!shown.contains("una-clave"), "{shown}");
    }
}
