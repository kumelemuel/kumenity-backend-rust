use aws_lc_rs::{
    aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey},
    hkdf::{HKDF_SHA256, Salt},
    rand::{SecureRandom, SystemRandom},
};
use bizmoune_application::ports::outbound::verification_code_sealing_service::VerificationCodeSealingService;
use bizmoune_domain::model::account::{
    account_id::AccountId, code_validation::CodeValidation, sealed_code::SealedCode,
};
use kernel::{BoxFuture, Fault};
use std::{fmt, future::ready};

/// Salt of the key derivation, and prefix of the authenticated data: a code
/// sealed for this use never opens in another use of the same key.
const DOMAIN: &[u8] = b"meseret:identity:outbox:verification-code:v1:";

/// Bytes of the authentication tag of AES-GCM.
const TAG_LEN: usize = 16;

/// Bytes of the code in the plaintext: a `u32`, big-endian.
const CODE_LEN: usize = 4;

/// `VerificationCodeSealingService` with AES-256-GCM (aws-lc-rs, D46, D48) and
/// its own key (`IDENTITY_OUTBOX_KEY`), used for nothing else. The AES key is
/// derived from it with HKDF-SHA256, so any key of `MIN_KEY_BYTES` or more
/// serves. Each seal draws its own nonce, and the account's id goes into the
/// authenticated data: the same code sealed twice gives two different seals,
/// and a seal only opens for its account.
///
/// A sealed code is the nonce, then the ciphertext and its tag. Without the
/// key, it says nothing about the code, and it cannot be altered without
/// `open` failing.
///
/// `Debug` hides the key, and no `Fault` carries it nor the code (ERR-4).
pub struct AesGcmVerificationCodeSealingAdapter {
    key: LessSafeKey,
    random: SystemRandom,
}

impl AesGcmVerificationCodeSealingAdapter {
    /// Bytes a key needs at least, as `VERIFICATION_CODE_KEY`.
    pub const MIN_KEY_BYTES: usize = 32;

    /// Fails with a key shorter than `MIN_KEY_BYTES`, without the key in the
    /// `Fault`: the configuration should not have let it through.
    pub fn new(key: &[u8]) -> Result<Self, Fault> {
        if key.len() < Self::MIN_KEY_BYTES {
            return Err(Fault::new(format!(
                "aes-gcm: la clave del outbox tiene menos de {} bytes",
                Self::MIN_KEY_BYTES
            )));
        }
        let prk = Salt::new(HKDF_SHA256, DOMAIN).extract(key);
        let info: &[&[u8]] = &[b"aes-256-gcm"];
        let okm = prk
            .expand(info, &AES_256_GCM)
            .map_err(|_| Fault::new("aes-gcm: no se pudo derivar la clave del outbox"))?;
        let key = UnboundKey::from(okm);
        Ok(Self {
            key: LessSafeKey::new(key),
            random: SystemRandom::new(),
        })
    }

    /// `DOMAIN`, the length of the id (8 bytes, big-endian) and the id: no
    /// other account gives the same bytes.
    fn aad(account: &AccountId) -> Vec<u8> {
        let id = account.as_str().as_bytes();
        let mut aad = DOMAIN.to_vec();
        aad.extend_from_slice(&(id.len() as u64).to_be_bytes());
        aad.extend_from_slice(id);
        aad
    }

    fn sealed(&self, account: &AccountId, code: &CodeValidation) -> Result<SealedCode, Fault> {
        let mut nonce = [0u8; NONCE_LEN];
        self.random
            .fill(&mut nonce)
            .map_err(|_| Fault::new("aes-gcm: no hay aleatoriedad para el nonce"))?;
        let mut in_out = code.value().to_be_bytes().to_vec();
        self.key
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(Self::aad(account)),
                &mut in_out,
            )
            .map_err(|_| Fault::new("aes-gcm: no se pudo sellar el código"))?;
        let mut sealed = nonce.to_vec();
        sealed.extend_from_slice(&in_out);
        Ok(SealedCode::new(sealed))
    }

    fn opened(&self, account: &AccountId, sealed: &SealedCode) -> Result<CodeValidation, Fault> {
        let not_sealed_here = || Fault::new("aes-gcm: el código sellado no abre con esta clave");
        let bytes = sealed.as_bytes();
        if bytes.len() != NONCE_LEN + CODE_LEN + TAG_LEN {
            return Err(not_sealed_here());
        }
        let (nonce, ciphertext) = bytes.split_at(NONCE_LEN);
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|_| not_sealed_here())?;
        let mut in_out = ciphertext.to_vec();
        let plain = self
            .key
            .open_in_place(nonce, Aad::from(Self::aad(account)), &mut in_out)
            .map_err(|_| not_sealed_here())?;
        let code = u32::from_be_bytes(plain.try_into().map_err(|_| not_sealed_here())?);
        CodeValidation::new(code).map_err(|_| not_sealed_here())
    }
}

impl fmt::Debug for AesGcmVerificationCodeSealingAdapter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AesGcmVerificationCodeSealingAdapter(<oculto>)")
    }
}

impl VerificationCodeSealingService for AesGcmVerificationCodeSealingAdapter {
    fn seal<'a>(
        &'a self,
        account: &'a AccountId,
        code: &'a CodeValidation,
    ) -> BoxFuture<'a, Result<SealedCode, Fault>> {
        Box::pin(ready(self.sealed(account, code)))
    }

    fn open<'a>(
        &'a self,
        account: &'a AccountId,
        sealed: &'a SealedCode,
    ) -> BoxFuture<'a, Result<CodeValidation, Fault>> {
        Box::pin(ready(self.opened(account, sealed)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bizmoune_application::{testing::block_on, verification_code_sealing_service_contract};

    const KEY: &[u8] = b"a-test-outbox-key-of-thirty-two-bytes-or-more";

    fn adapter() -> AesGcmVerificationCodeSealingAdapter {
        AesGcmVerificationCodeSealingAdapter::new(KEY).expect("a key of 32 bytes or more")
    }

    fn ana() -> AccountId {
        AccountId::new("id-ana".to_string())
    }

    fn code(value: u32) -> CodeValidation {
        CodeValidation::new(value).expect("a valid code")
    }

    fn seal(adapter: &AesGcmVerificationCodeSealingAdapter, account: &AccountId) -> SealedCode {
        block_on(adapter.seal(account, &code(424_242))).expect("seals")
    }

    verification_code_sealing_service_contract! {
        new_service: adapter(),
        run: block_on,
    }

    #[test]
    fn a_key_shorter_than_32_bytes_is_refused() {
        assert!(AesGcmVerificationCodeSealingAdapter::new(&[7; 31]).is_err());
        assert!(AesGcmVerificationCodeSealingAdapter::new(&[7; 32]).is_ok());
    }

    /// D48: a seal only opens for the account it was sealed for.
    #[test]
    fn a_seal_does_not_open_for_another_account() {
        let adapter = adapter();
        let sealed = seal(&adapter, &ana());

        let result = block_on(adapter.open(&AccountId::new("id-bea".to_string()), &sealed));

        assert!(result.is_err(), "{result:?}");
    }

    #[test]
    fn a_seal_does_not_open_with_another_key() {
        let sealed = seal(&adapter(), &ana());
        let other =
            AesGcmVerificationCodeSealingAdapter::new(b"another-outbox-key-of-thirty-two-bytes")
                .expect("a key of 32 bytes or more");

        let result = block_on(other.open(&ana(), &sealed));

        assert!(result.is_err(), "{result:?}");
    }

    /// Any altered byte, of the nonce, the ciphertext or the tag, fails.
    #[test]
    fn an_altered_seal_does_not_open() {
        let adapter = adapter();
        let sealed = seal(&adapter, &ana());

        for index in 0..sealed.as_bytes().len() {
            let mut bytes = sealed.as_bytes().to_vec();
            bytes[index] ^= 0x01;

            let result = block_on(adapter.open(&ana(), &SealedCode::new(bytes)));

            assert!(result.is_err(), "byte {index}: {result:?}");
        }
    }

    /// Each seal draws its own nonce: two seals of the same code differ, so
    /// the outbox does not show which accounts wait for the same code.
    #[test]
    fn the_same_code_seals_differently_each_time() {
        let adapter = adapter();

        assert_ne!(seal(&adapter, &ana()), seal(&adapter, &ana()));
    }

    #[test]
    fn a_seal_is_the_nonce_the_ciphertext_and_the_tag() {
        assert_eq!(
            seal(&adapter(), &ana()).as_bytes().len(),
            NONCE_LEN + CODE_LEN + TAG_LEN
        );
    }

    #[test]
    fn debug_does_not_show_the_key() {
        let shown = format!("{:?}", adapter());

        assert_eq!(shown, "AesGcmVerificationCodeSealingAdapter(<oculto>)");
    }
}
