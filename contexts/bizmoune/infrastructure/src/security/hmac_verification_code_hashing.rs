use bizmoune_application::ports::outbound::verification_code_hashing_service::VerificationCodeHashingService;
use bizmoune_domain::model::account::{
    account_id::AccountId, code_digest::CodeDigest, code_validation::CodeValidation,
};
use hmac::{Hmac, Mac};
use kernel::{BoxFuture, Fault};
use sha2::Sha256;
use std::{fmt, future::ready};

/// Prefix of every message: a digest of this use never matches one of
/// another use of the same key. `v2` binds the account (`v1` was the code
/// alone, never released); `v3` is the name of Meseret (R3b, D39): `v2`
/// started with `kumenity:iam:`, and its codes are no longer valid.
const DOMAIN: &[u8] = b"meseret:identity:verification-code:v3:";

/// `VerificationCodeHashingService` with HMAC-SHA256 and its own key (D24),
/// used for nothing else: the digest of a code, without the key, cannot be
/// checked against the million possible codes. The account's id goes into
/// the message: the same code in two accounts gives two digests.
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

    /// HMAC of `DOMAIN`, the length of the id (8 bytes, big-endian), the id
    /// and the code in decimal. The fixed-length prefix keeps the message
    /// unambiguous: no other id and code give the same bytes.
    fn digest(&self, account: &AccountId, code: &CodeValidation) -> CodeDigest {
        let id = account.as_str().as_bytes();
        let mut mac = self.keyed.clone();
        mac.update(DOMAIN);
        mac.update(&(id.len() as u64).to_be_bytes());
        mac.update(id);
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
    fn hash<'a>(
        &'a self,
        account: &'a AccountId,
        code: &'a CodeValidation,
    ) -> BoxFuture<'a, Result<CodeDigest, Fault>> {
        // Microseconds of CPU: computed inline (RS-3 asks for the blocking
        // pool only for costly work, like Argon2).
        Box::pin(ready(Ok(self.digest(account, code))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bizmoune_application::{testing::block_on, verification_code_hashing_service_contract};

    const KEY: &str = "una-clave-de-prueba-de-32-bytes-o-mas";
    const OTHER_KEY: &str = "otra-clave-de-prueba-de-32-bytes-o-mas";

    fn adapter(key: &str) -> HmacVerificationCodeHashingAdapter {
        HmacVerificationCodeHashingAdapter::new(key.as_bytes())
            .expect("invariante: clave de prueba de 32 bytes o más")
    }

    const ACCOUNT: &str = "acc-1";

    fn hash(adapter: &HmacVerificationCodeHashingAdapter, code: u32) -> CodeDigest {
        hash_for(adapter, ACCOUNT, code)
    }

    fn hash_for(
        adapter: &HmacVerificationCodeHashingAdapter,
        account: &str,
        code: u32,
    ) -> CodeDigest {
        block_on(adapter.hash(
            &AccountId::new(account.to_string()),
            &CodeValidation::new(code).expect("invariante: código de prueba válido"),
        ))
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

    /// D24: the digest is bound to the account. Two accounts waiting for
    /// the same code keep different digests, so the store does not reveal it.
    #[test]
    fn the_same_code_in_two_accounts_gives_different_digests() {
        assert_ne!(
            hash_for(&adapter(KEY), "acc-1", 123_456),
            hash_for(&adapter(KEY), "acc-2", 123_456)
        );
    }

    /// It is HMAC-SHA256 of the prefix, the length of the id (8 bytes,
    /// big-endian), the id and the code in decimal: the digest of a known
    /// key, account and code, computed apart (Python `hmac` and
    /// `openssl dgst -sha256 -hmac`).
    #[test]
    fn is_hmac_sha256_of_the_prefixed_account_and_code() {
        let digest = hash_for(&adapter(KEY), ACCOUNT, 123_456);

        assert_eq!(
            hex(digest.as_bytes()),
            "ab2c7750932625baf2a65052918e80e3fa4a7350a84da61f29a5c6a0b70cbf8f",
            "HMAC-SHA256(\"{KEY}\", \"meseret:identity:verification-code:v3:\" + 5u64 BE + \"acc-1\" + \"123456\")"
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
