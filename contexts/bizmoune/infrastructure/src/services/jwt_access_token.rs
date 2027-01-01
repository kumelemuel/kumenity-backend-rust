use bizmoune_application::ports::outbound::{
    access_token_service::AccessTokenService,
    dtos::access_token_payloads::{AccessTokenVerdict, VerificationKey},
};
use jsonwebtoken::{
    Algorithm, DecodingKey, EncodingKey, Header, Validation, decode, decode_header, encode,
    errors::ErrorKind,
    jwk::{AlgorithmParameters, Jwk, ThumbprintHash},
};
use kernel::{BoxFuture, Fault};
use serde::{Deserialize, Serialize};
use simple_asn1::ASN1Block;
use std::{
    fmt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

/// The `typ` of the access tokens (RFC 9068, §2.1).
const TOKEN_TYPE: &str = "at+jwt";

/// The smallest RSA modulus a signing key may have, in bits (RFC 7518,
/// §3.3; D45).
pub const MIN_RSA_BITS: usize = 2048;

/// Why a PEM file is not a signing key of the `oasis`. It stops the start:
/// the composition root tells the operator which file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigningKeyError {
    /// Not an RSA private key in PEM (PKCS#1 or PKCS#8, unencrypted).
    NotAnRsaPrivateKey,
    /// An RSA key with fewer than `MIN_RSA_BITS` bits.
    TooShort { bits: usize },
}

impl fmt::Display for SigningKeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAnRsaPrivateKey => {
                write!(f, "not an unencrypted RSA private key in PEM")
            }
            Self::TooShort { bits } => {
                write!(f, "an RSA key of {bits} bits, fewer than {MIN_RSA_BITS}")
            }
        }
    }
}

/// Why a set of signing keys cannot sign. It stops the start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SigningKeysError {
    /// No key of the set has the `kid` that should sign.
    ActiveKeyMissing,
    /// Two keys of the set are the same key (the same `kid`).
    DuplicateKey { kid: String },
}

impl fmt::Display for SigningKeysError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ActiveKeyMissing => write!(f, "no key has the active kid"),
            Self::DuplicateKey { kid } => write!(f, "the key {kid} is there twice"),
        }
    }
}

/// An RSA private key of the `oasis`, with its `kid`: the JWK thumbprint of
/// its public key (RFC 7638, SHA-256).
///
/// `Debug` is written by hand so it only shows the `kid` (ERR-4).
#[derive(Clone)]
pub struct SigningKey {
    kid: String,
    encoding: EncodingKey,
    decoding: DecodingKey,
    modulus: String,
    exponent: String,
}

impl fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SigningKey")
            .field("kid", &self.kid)
            .finish_non_exhaustive()
    }
}

impl SigningKey {
    /// Reads an unencrypted RSA private key in PEM (PKCS#1 or PKCS#8) of at
    /// least `MIN_RSA_BITS` bits.
    pub fn from_pem(pem: &[u8]) -> Result<Self, SigningKeyError> {
        let encoding =
            EncodingKey::from_rsa_pem(pem).map_err(|_| SigningKeyError::NotAnRsaPrivateKey)?;
        // Before anything else: aws-lc does not even open a key that short.
        let bits =
            private_modulus_bits(encoding.as_bytes()).ok_or(SigningKeyError::NotAnRsaPrivateKey)?;
        if bits < MIN_RSA_BITS {
            return Err(SigningKeyError::TooShort { bits });
        }
        let jwk = Jwk::from_encoding_key(&encoding, Algorithm::RS256)
            .map_err(|_| SigningKeyError::NotAnRsaPrivateKey)?;
        let AlgorithmParameters::RSA(rsa) = &jwk.algorithm else {
            return Err(SigningKeyError::NotAnRsaPrivateKey);
        };
        let kid = jwk
            .thumbprint(ThumbprintHash::SHA256)
            .map_err(|_| SigningKeyError::NotAnRsaPrivateKey)?;
        let decoding = DecodingKey::from_rsa_components(&rsa.n, &rsa.e)
            .map_err(|_| SigningKeyError::NotAnRsaPrivateKey)?;
        Ok(Self {
            kid,
            modulus: rsa.n.clone(),
            exponent: rsa.e.clone(),
            encoding,
            decoding,
        })
    }

    pub fn kid(&self) -> &str {
        &self.kid
    }
}

/// How many bits the modulus of `der` has, if `der` is an RSA private key
/// (PKCS#1, RFC 8017, §A.1.2: `version` 0, then `modulus`, and seven more
/// integers). A public key (`modulus` and `publicExponent`) is not one.
fn private_modulus_bits(der: &[u8]) -> Option<usize> {
    let blocks = simple_asn1::from_der(der).ok()?;
    let [ASN1Block::Sequence(_, fields)] = blocks.as_slice() else {
        return None;
    };
    match fields.as_slice() {
        [
            ASN1Block::Integer(_, version),
            ASN1Block::Integer(_, modulus),
            rest @ ..,
        ] if version.bits() == 0 && rest.len() == 7 => usize::try_from(modulus.bits()).ok(),
        _ => None,
    }
}

/// The keys of the `oasis`: the active one signs, and all of them verify,
/// so a token signed with a key that is no longer active still verifies
/// until its `exp` while the key stays in the set (rotation).
#[derive(Debug, Clone)]
pub struct SigningKeys {
    keys: Vec<SigningKey>,
    active: usize,
}

impl SigningKeys {
    /// `keys`, with the one whose `kid` is `active_kid` as the signing key.
    pub fn new(keys: Vec<SigningKey>, active_kid: &str) -> Result<Self, SigningKeysError> {
        for (index, key) in keys.iter().enumerate() {
            if keys[..index].iter().any(|other| other.kid == key.kid) {
                return Err(SigningKeysError::DuplicateKey {
                    kid: key.kid.clone(),
                });
            }
        }
        let active = keys
            .iter()
            .position(|key| key.kid == active_kid)
            .ok_or(SigningKeysError::ActiveKeyMissing)?;
        Ok(Self { keys, active })
    }

    fn active(&self) -> &SigningKey {
        &self.keys[self.active]
    }

    fn find(&self, kid: &str) -> Option<&SigningKey> {
        self.keys.iter().find(|key| key.kid == kid)
    }
}

/// `AccessTokenService` with JWT access tokens (RFC 9068) signed with
/// `RS256` (D45): `typ` `at+jwt`, the `kid` of the active key in the
/// header, and `iss`, `exp`, `aud`, `sub`, `client_id`, `iat` and `jti`.
/// `sub` is the account id. `iss`, `aud` and `client_id` are the issuer URL:
/// the `oasis` is the client and the resource server of its own login until
/// the villages are OIDC clients.
///
/// `verify` takes the key by the `kid` of the token and requires `RS256`,
/// `typ` `at+jwt`, the issuer as `iss` and as `aud`, and every claim.
///
/// `Fault` is only for technical failures: an expiry that overflows the
/// clock in `issue`, a key or validation that cannot check a token in
/// `verify`.
pub struct JwtAccessTokenAdapter {
    keys: SigningKeys,
    issuer: String,
    validation: Validation,
    ttl_seconds: u64,
}

impl JwtAccessTokenAdapter {
    pub fn new(keys: SigningKeys, issuer: String, ttl_seconds: u64) -> Self {
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
        validation.set_issuer(&[&issuer]);
        validation.set_audience(&[&issuer]);
        // The server never writes `nbf`, but one in the future is not yet
        // valid.
        validation.validate_nbf = true;
        Self {
            keys,
            issuer,
            validation,
            ttl_seconds,
        }
    }
}

/// The claims of RFC 9068, §2.2. All of them are required to verify.
#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    iss: String,
    exp: u64,
    aud: String,
    sub: String,
    client_id: String,
    iat: u64,
    jti: String,
}

impl AccessTokenService for JwtAccessTokenAdapter {
    fn issue<'a>(&'a self, account_id: &'a str) -> BoxFuture<'a, Result<String, Fault>> {
        Box::pin(async move {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| Fault::new("jwt: the clock is before the Unix epoch"))?;
            let exp = now
                .checked_add(Duration::from_secs(self.ttl_seconds))
                .map(|d| d.as_secs())
                .ok_or_else(|| Fault::new("jwt: unable to calculate expiration time"))?;

            let claims = Claims {
                iss: self.issuer.clone(),
                exp,
                aud: self.issuer.clone(),
                sub: account_id.to_string(),
                client_id: self.issuer.clone(),
                iat: now.as_secs(),
                jti: uuid::Uuid::new_v4().to_string(),
            };

            let key = self.keys.active();
            let mut header = Header::new(Algorithm::RS256);
            header.typ = Some(TOKEN_TYPE.to_string());
            header.kid = Some(key.kid.clone());

            Ok(encode(&header, &claims, &key.encoding)?)
        })
    }

    /// A token that is not ours is `Invalid` (ERR-3.1): malformed, of
    /// another `typ`, without a `kid` or with one of no key of the set, with
    /// another signature or algorithm (`none`, `HS256`), expired, not yet
    /// valid, of another issuer or audience, or without its claims. The
    /// reason is not told apart, because nobody branches on it.
    ///
    /// Any other error is about the key or the validation, not the token: a
    /// `Fault`, so a misconfiguration is a 500 and not a 401 for everyone.
    fn verify<'a>(&'a self, token: &'a str) -> BoxFuture<'a, Result<AccessTokenVerdict, Fault>> {
        Box::pin(async move {
            let header = match decode_header(token) {
                Ok(header) => header,
                Err(error) if is_about_the_token(error.kind()) => {
                    return Ok(AccessTokenVerdict::Invalid);
                }
                Err(error) => return Err(error.into()),
            };
            // RFC 9068, §4: `at+jwt` or `application/at+jwt`, and nothing
            // else.
            let typ = header.typ.as_deref().map(str::to_ascii_lowercase);
            if !matches!(typ.as_deref(), Some("at+jwt" | "application/at+jwt")) {
                return Ok(AccessTokenVerdict::Invalid);
            }
            let Some(key) = header.kid.as_deref().and_then(|kid| self.keys.find(kid)) else {
                return Ok(AccessTokenVerdict::Invalid);
            };
            match decode::<Claims>(token, &key.decoding, &self.validation) {
                Ok(data) => Ok(AccessTokenVerdict::Valid {
                    account_id: data.claims.sub,
                }),
                Err(error) if is_about_the_token(error.kind()) => Ok(AccessTokenVerdict::Invalid),
                Err(error) => Err(error.into()),
            }
        })
    }

    fn verification_keys(&self) -> BoxFuture<'_, Result<Vec<VerificationKey>, Fault>> {
        Box::pin(async move {
            Ok(self
                .keys
                .keys
                .iter()
                .map(|key| VerificationKey {
                    kid: key.kid.clone(),
                    alg: "RS256".to_string(),
                    modulus: key.modulus.clone(),
                    exponent: key.exponent.clone(),
                })
                .collect())
        })
    }
}

fn is_about_the_token(kind: &ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::InvalidToken
            | ErrorKind::InvalidSignature
            | ErrorKind::InvalidAlgorithm
            | ErrorKind::InvalidAlgorithmName
            | ErrorKind::ExpiredSignature
            | ErrorKind::ImmatureSignature
            | ErrorKind::MissingRequiredClaim(_)
            | ErrorKind::InvalidClaimFormat(_)
            | ErrorKind::InvalidIssuer
            | ErrorKind::InvalidAudience
            | ErrorKind::InvalidSubject
            | ErrorKind::Base64(_)
            | ErrorKind::Json(_)
            | ErrorKind::Utf8(_)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
    use bizmoune_application::{access_token_service_contract, testing::block_on};
    use jsonwebtoken::get_current_timestamp;
    use serde_json::{Value, json};

    const KEY_A: &str = include_str!("testdata/rsa-2048-a.pem");
    const KEY_B: &str = include_str!("testdata/rsa-2048-b.pem");
    const KEY_PKCS1: &str = include_str!("testdata/rsa-2048-pkcs1.pem");
    const KEY_1024: &str = include_str!("testdata/rsa-1024.pem");
    const PUBLIC_KEY_A: &str = include_str!("testdata/rsa-2048-a.pub.pem");
    /// The RFC 7638 thumbprints of `KEY_A` and `KEY_PKCS1`, computed outside
    /// the library from the modulus and exponent `openssl` shows.
    const KID_A: &str = "L-fbXMI9wAZayHw6feh0ILIjSW2VBQR7P4LD8bLloXA";
    const KID_PKCS1: &str = "VDJEjWQ5bkgS7F0gHRhNOk6l0ope_456_cJEIqNhKSc";
    const ISSUER: &str = "https://oasis.example";
    const ALICE: &str = "6f1c1b2e-3d4a-4b5c-8d9e-0f1a2b3c4d5e";

    fn key(pem: &str) -> SigningKey {
        SigningKey::from_pem(pem.as_bytes()).expect("a valid signing key")
    }

    /// The adapter with `pems` and the key of `active` signing.
    fn service_with(pems: &[&str], active: &str) -> JwtAccessTokenAdapter {
        let keys = pems.iter().map(|pem| key(pem)).collect();
        let active = key(active).kid;
        JwtAccessTokenAdapter::new(
            SigningKeys::new(keys, &active).expect("the active key is there"),
            ISSUER.to_string(),
            3600,
        )
    }

    fn service() -> JwtAccessTokenAdapter {
        service_with(&[KEY_A], KEY_A)
    }

    fn header_of(token: &str) -> Value {
        part_of(token, 0)
    }

    fn claims_of(token: &str) -> Value {
        part_of(token, 1)
    }

    fn part_of(token: &str, index: usize) -> Value {
        let part = token.split('.').nth(index).expect("three parts");
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(part).expect("base64url")).expect("JSON")
    }

    /// The claims of a token of `ISSUER` for `sub`, valid for an hour.
    fn claims_for(sub: &str) -> Value {
        let now = get_current_timestamp();
        json!({
            "iss": ISSUER, "aud": ISSUER, "client_id": ISSUER, "sub": sub,
            "iat": now, "exp": now + 3600, "jti": "a-jti",
        })
    }

    /// `claims`, signed with `pem` and the `header` given.
    fn signed(header: Header, claims: &Value, pem: &str) -> String {
        encode(
            &header,
            claims,
            &EncodingKey::from_rsa_pem(pem.as_bytes()).expect("RSA PEM"),
        )
        .expect("RS256 signs")
    }

    fn rs256_header(kid: &str) -> Header {
        let mut header = Header::new(Algorithm::RS256);
        header.typ = Some(TOKEN_TYPE.to_string());
        header.kid = Some(kid.to_string());
        header
    }

    /// A token built by hand: `header` and `claims` in base64url and
    /// `signature` as is.
    fn raw_token(header: &Value, claims: &Value, signature: &str) -> String {
        format!(
            "{}.{}.{signature}",
            URL_SAFE_NO_PAD.encode(header.to_string()),
            URL_SAFE_NO_PAD.encode(claims.to_string())
        )
    }

    /// An HS256 token with the `kid` of `KEY_A`, signed with `secret`.
    fn hs256_token(secret: &[u8]) -> String {
        let mut header = Header::new(Algorithm::HS256);
        header.typ = Some(TOKEN_TYPE.to_string());
        header.kid = Some(KID_A.to_string());
        encode(
            &header,
            &claims_for(ALICE),
            &EncodingKey::from_secret(secret).expect("HMAC key"),
        )
        .expect("HS256 signs")
    }

    fn assert_invalid(service: &JwtAccessTokenAdapter, token: &str) {
        let result = block_on(service.verify(token));
        assert!(
            matches!(result, Ok(AccessTokenVerdict::Invalid)),
            "{result:?}"
        );
    }

    fn assert_valid(service: &JwtAccessTokenAdapter, token: &str) {
        let result = block_on(service.verify(token));
        assert_eq!(
            result.ok(),
            Some(AccessTokenVerdict::Valid {
                account_id: ALICE.to_string()
            })
        );
    }

    // ---------- keys ----------

    #[test]
    fn the_kid_is_the_rfc_7638_thumbprint_of_the_key() {
        assert_eq!(key(KEY_A).kid(), KID_A);
        assert_eq!(key(KEY_PKCS1).kid(), KID_PKCS1);
    }

    #[test]
    fn a_key_shorter_than_2048_bits_is_rejected() {
        let result = SigningKey::from_pem(KEY_1024.as_bytes());

        assert_eq!(result.err(), Some(SigningKeyError::TooShort { bits: 1024 }));
    }

    #[test]
    fn a_public_key_is_not_a_signing_key() {
        let result = SigningKey::from_pem(PUBLIC_KEY_A.as_bytes());

        assert_eq!(result.err(), Some(SigningKeyError::NotAnRsaPrivateKey));
    }

    #[test]
    fn a_file_that_is_not_pem_is_not_a_signing_key() {
        let result = SigningKey::from_pem(b"not a key");

        assert_eq!(result.err(), Some(SigningKeyError::NotAnRsaPrivateKey));
    }

    #[test]
    fn the_keys_need_the_active_one() {
        let result = SigningKeys::new(vec![key(KEY_A)], &key(KEY_B).kid);

        assert_eq!(result.err(), Some(SigningKeysError::ActiveKeyMissing));
    }

    #[test]
    fn the_same_key_twice_is_rejected() {
        let result = SigningKeys::new(vec![key(KEY_A), key(KEY_A)], KID_A);

        assert_eq!(
            result.err(),
            Some(SigningKeysError::DuplicateKey {
                kid: KID_A.to_string()
            })
        );
    }

    #[test]
    fn debug_of_a_key_shows_only_its_kid() {
        let shown = format!("{:?}", key(KEY_A));

        assert!(shown.contains(KID_A), "{shown}");
        assert!(!shown.contains("encoding"), "{shown}");
    }

    // ---------- the token ----------

    #[test]
    fn the_token_is_an_rs256_at_jwt_with_the_active_kid() {
        let token = block_on(service_with(&[KEY_A, KEY_B], KEY_B).issue(ALICE)).expect("issue");

        assert_eq!(
            header_of(&token),
            json!({ "alg": "RS256", "typ": "at+jwt", "kid": key(KEY_B).kid })
        );
    }

    #[test]
    fn the_token_carries_the_claims_of_rfc_9068() {
        let before = get_current_timestamp();
        let token = block_on(service().issue(ALICE)).expect("issue");
        let after = get_current_timestamp();

        let claims = claims_of(&token);

        let mut names: Vec<&str> = claims
            .as_object()
            .expect("an object")
            .keys()
            .map(String::as_str)
            .collect();
        names.sort_unstable();
        assert_eq!(
            names,
            ["aud", "client_id", "exp", "iat", "iss", "jti", "sub"]
        );
        assert_eq!(claims["iss"], ISSUER);
        assert_eq!(claims["aud"], ISSUER);
        assert_eq!(claims["client_id"], ISSUER);
        assert_eq!(claims["sub"], ALICE);
        let iat = claims["iat"].as_u64().expect("iat in seconds");
        assert!((before..=after).contains(&iat), "{iat}");
        assert_eq!(claims["exp"].as_u64(), Some(iat + 3600));
        let jti = claims["jti"].as_str().expect("jti");
        assert!(uuid::Uuid::parse_str(jti).is_ok(), "{jti}");
    }

    #[test]
    fn each_token_has_its_own_jti() {
        let service = service();
        let first = block_on(service.issue(ALICE)).expect("issue");
        let second = block_on(service.issue(ALICE)).expect("issue");

        assert_ne!(claims_of(&first)["jti"], claims_of(&second)["jti"]);
    }

    /// What a third party does: takes the key of the `kid` from the
    /// published keys and checks the token with it alone.
    #[test]
    fn the_published_keys_verify_the_token() {
        let service = service_with(&[KEY_A, KEY_B], KEY_A);
        let token = block_on(service.issue(ALICE)).expect("issue");
        let keys = block_on(service.verification_keys()).expect("keys");
        let kid = header_of(&token)["kid"].as_str().expect("kid").to_string();

        let published = keys.iter().find(|key| key.kid == kid).expect("published");
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[ISSUER]);
        validation.set_audience(&[ISSUER]);
        let decoded = decode::<Value>(
            &token,
            &DecodingKey::from_rsa_components(&published.modulus, &published.exponent)
                .expect("RSA components"),
            &validation,
        );

        assert_eq!(decoded.expect("verifies").claims["sub"], ALICE);
        assert_eq!(published.alg, "RS256");
    }

    #[test]
    fn every_key_of_the_set_is_published() {
        let service = service_with(&[KEY_A, KEY_B], KEY_A);

        let keys = block_on(service.verification_keys()).expect("keys");

        let kids: Vec<&str> = keys.iter().map(|key| key.kid.as_str()).collect();
        assert_eq!(kids, [KID_A, key(KEY_B).kid()]);
        assert_eq!(keys[0].exponent, "AQAB");
    }

    // ---------- rejections ----------

    #[test]
    fn a_token_with_alg_none_is_invalid() {
        let token = raw_token(
            &json!({ "alg": "none", "typ": "at+jwt", "kid": KID_A }),
            &claims_for(ALICE),
            "",
        );

        assert_invalid(&service(), &token);
    }

    #[test]
    fn an_hs256_token_is_invalid() {
        assert_invalid(
            &service(),
            &hs256_token(b"a-secret-of-thirty-two-bytes-or-more"),
        );
    }

    /// The algorithm confusion attack: HS256 with the public key, which
    /// anyone has, as the secret.
    #[test]
    fn an_hs256_token_signed_with_the_public_key_is_invalid() {
        let service = service();

        assert_invalid(&service, &hs256_token(PUBLIC_KEY_A.as_bytes()));
        let keys = block_on(service.verification_keys()).expect("keys");
        assert_invalid(&service, &hs256_token(keys[0].modulus.as_bytes()));
    }

    #[test]
    fn a_token_with_an_unknown_kid_is_invalid() {
        let token = signed(rs256_header("an-unknown-kid"), &claims_for(ALICE), KEY_A);

        assert_invalid(&service(), &token);
    }

    #[test]
    fn a_token_without_kid_is_invalid() {
        let mut header = rs256_header(KID_A);
        header.kid = None;

        assert_invalid(&service(), &signed(header, &claims_for(ALICE), KEY_A));
    }

    #[test]
    fn a_token_with_the_kid_of_another_key_is_invalid() {
        let token = signed(rs256_header(KID_A), &claims_for(ALICE), KEY_B);

        assert_invalid(&service_with(&[KEY_A, KEY_B], KEY_A), &token);
    }

    #[test]
    fn a_token_of_another_typ_is_invalid() {
        let mut header = rs256_header(KID_A);
        header.typ = Some("JWT".to_string());

        assert_invalid(&service(), &signed(header, &claims_for(ALICE), KEY_A));
    }

    #[test]
    fn the_typ_application_at_jwt_is_accepted() {
        let mut header = rs256_header(KID_A);
        header.typ = Some("application/at+jwt".to_string());

        assert_valid(&service(), &signed(header, &claims_for(ALICE), KEY_A));
    }

    #[test]
    fn a_token_of_another_issuer_is_invalid() {
        let mut claims = claims_for(ALICE);
        claims["iss"] = json!("https://another.example");

        assert_invalid(&service(), &signed(rs256_header(KID_A), &claims, KEY_A));
    }

    #[test]
    fn a_token_for_another_audience_is_invalid() {
        let mut claims = claims_for(ALICE);
        claims["aud"] = json!("https://a-village.example");

        assert_invalid(&service(), &signed(rs256_header(KID_A), &claims, KEY_A));
    }

    #[test]
    fn a_token_without_one_of_its_claims_is_invalid() {
        for claim in ["iss", "exp", "aud", "sub", "client_id", "iat", "jti"] {
            let mut claims = claims_for(ALICE);
            claims
                .as_object_mut()
                .expect("an object")
                .remove(claim)
                .expect("the claim is there");

            let token = signed(rs256_header(KID_A), &claims, KEY_A);

            let result = block_on(service().verify(&token));
            assert!(
                matches!(result, Ok(AccessTokenVerdict::Invalid)),
                "without {claim}: {result:?}"
            );
        }
    }

    #[test]
    fn a_token_not_yet_valid_is_invalid() {
        let mut claims = claims_for(ALICE);
        claims["nbf"] = json!(get_current_timestamp() + 3600);

        assert_invalid(&service(), &signed(rs256_header(KID_A), &claims, KEY_A));
    }

    /// RFC 7515, §4.1.11: an extension in `crit` that the verifier does not
    /// understand makes the token invalid. Fixed here in case the library
    /// changes.
    #[test]
    fn a_token_with_an_unknown_crit_is_invalid() {
        let mut header = rs256_header(KID_A);
        header.crit = Some(vec!["an-unknown-extension".to_string()]);

        assert_invalid(&service(), &signed(header, &claims_for(ALICE), KEY_A));
    }

    #[test]
    fn a_hand_built_token_of_ours_is_valid() {
        assert_valid(
            &service(),
            &signed(rs256_header(KID_A), &claims_for(ALICE), KEY_A),
        );
    }

    // ---------- rotation ----------

    /// The key that signed is no longer the active one, but it is still in
    /// the set: its tokens stay valid until their `exp`.
    #[test]
    fn a_token_of_a_key_no_longer_active_is_still_valid() {
        let token = block_on(service_with(&[KEY_A, KEY_B], KEY_A).issue(ALICE)).expect("issue");

        let rotated = service_with(&[KEY_A, KEY_B], KEY_B);

        assert_valid(&rotated, &token);
        let new = block_on(rotated.issue(ALICE)).expect("issue");
        assert_eq!(header_of(&new)["kid"], key(KEY_B).kid);
    }

    #[test]
    fn a_token_of_a_key_removed_from_the_set_is_invalid() {
        let token = block_on(service_with(&[KEY_A, KEY_B], KEY_A).issue(ALICE)).expect("issue");

        assert_invalid(&service_with(&[KEY_B], KEY_B), &token);
    }

    // ---------- faults ----------

    #[test]
    fn issue_is_a_fault_when_the_expiry_overflows_the_clock() {
        let keys = SigningKeys::new(vec![key(KEY_A)], KID_A).expect("keys");
        let service = JwtAccessTokenAdapter::new(keys, ISSUER.to_string(), u64::MAX);

        let result = block_on(service.issue(ALICE));

        assert!(result.is_err(), "{result:?}");
    }

    /// A verification key of another family (HMAC) cannot check an RS256
    /// token: the fault is the key's, not the token's.
    #[test]
    fn a_misconfigured_key_is_a_fault_not_an_invalid_verdict() {
        let mut service = service();
        let token = block_on(service.issue(ALICE)).expect("issue");
        service.keys.keys[0].decoding = DecodingKey::from_secret(b"not an RSA key").expect("HMAC");

        let result = block_on(service.verify(&token));

        assert!(result.is_err(), "{result:?}");
    }

    /// A token for `account_id` signed with the key of the service that
    /// expired beyond the 60 s leeway of the validation.
    fn expired_token(service: &JwtAccessTokenAdapter, account_id: &str) -> String {
        let mut claims = claims_for(account_id);
        let past = get_current_timestamp() - 120;
        claims["iat"] = json!(past - 3600);
        claims["exp"] = json!(past);
        encode(
            &rs256_header(&service.keys.active().kid),
            &claims,
            &service.keys.active().encoding,
        )
        .expect("invariante: RS256 siempre firma")
    }

    access_token_service_contract! {
        new_service: service(),
        expired_token: expired_token,
        another_issuer: service_with(&[KEY_B], KEY_B),
        run: block_on,
    }
}
