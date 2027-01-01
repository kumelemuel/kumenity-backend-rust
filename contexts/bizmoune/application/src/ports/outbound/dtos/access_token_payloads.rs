//! Payloads de `AccessTokenService`.

/// Respuesta del verificador. `Invalid` es éxito del puerto (ERR-3): qué hacer
/// con él lo decide el caso de uso.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessTokenVerdict {
    /// Firma válida y vigente; `account_id` es la cuenta a la que se emitió.
    Valid { account_id: String },
    /// Mal formado, con otra firma o vencido. El motivo no viaja: nadie
    /// ramifica por él.
    Invalid,
}

/// Una clave pública que verifica los tokens que emite el servicio, con los
/// miembros de su JWK (RFC 7517, §4; RFC 7518, §6.3.1): la publica el JWKS.
/// Es RSA porque el `oasis` firma con `RS256` (D45).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerificationKey {
    /// El `kid` de los tokens que verifica.
    pub kid: String,
    /// El algoritmo con el que firma (`alg`).
    pub alg: String,
    /// El módulo, en base64url sin relleno (`n`).
    pub modulus: String,
    /// El exponente público, en base64url sin relleno (`e`).
    pub exponent: String,
}
