/// Output contract: no domain types nor port payloads (HEX-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListVerificationKeysResponse {
    pub keys: Vec<PublishedVerificationKey>,
}

/// One public key, with the members of its JWK (RFC 7517; RFC 7518,
/// §6.3.1): `kid`, `alg`, `n` and `e`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PublishedVerificationKey {
    pub kid: String,
    pub alg: String,
    pub modulus: String,
    pub exponent: String,
}
