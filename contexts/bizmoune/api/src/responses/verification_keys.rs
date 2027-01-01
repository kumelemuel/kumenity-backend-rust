use bizmoune_application::queries::list_verification_keys::{
    ListVerificationKeysResponse, PublishedVerificationKey,
};
use serde::Serialize;

/// A JWK Set (RFC 7517, §5): the public keys that verify the access tokens.
#[derive(Serialize)]
pub struct ListVerificationKeysHttpResponse {
    pub keys: Vec<RsaJwkHttpResponse>,
}

/// The public JWK of an RSA key (RFC 7517, §4; RFC 7518, §6.3.1), only for
/// signatures (`use` `sig`).
#[derive(Serialize)]
pub struct RsaJwkHttpResponse {
    pub kty: &'static str,
    #[serde(rename = "use")]
    pub usage: &'static str,
    pub alg: String,
    pub kid: String,
    pub n: String,
    pub e: String,
}

impl From<ListVerificationKeysResponse> for ListVerificationKeysHttpResponse {
    fn from(dto: ListVerificationKeysResponse) -> Self {
        Self {
            keys: dto.keys.into_iter().map(RsaJwkHttpResponse::from).collect(),
        }
    }
}

impl From<PublishedVerificationKey> for RsaJwkHttpResponse {
    fn from(key: PublishedVerificationKey) -> Self {
        Self {
            kty: "RSA",
            usage: "sig",
            alg: key.alg,
            kid: key.kid,
            n: key.modulus,
            e: key.exponent,
        }
    }
}
