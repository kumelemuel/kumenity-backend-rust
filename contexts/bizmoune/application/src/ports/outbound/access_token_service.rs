use super::dtos::access_token_payloads::{AccessTokenVerdict, VerificationKey};
use kernel::{BoxFuture, Fault};

/// Issues access tokens for an account and verifies them (HEX-5). `Service`
/// is the last-resort role: signing and checking a token is a local
/// technical utility, neither persistence nor a third party.
///
/// The port declares no errors (ERR-3): a malformed, tampered or expired
/// token is an answer, `AccessTokenVerdict::Invalid`. Only a technical
/// failure (a misconfigured key, a clock that cannot compute the expiry) is
/// a `Fault`.
pub trait AccessTokenService: Send + Sync {
    fn issue<'a>(&'a self, account_id: &'a str) -> BoxFuture<'a, Result<String, Fault>>;
    fn verify<'a>(&'a self, token: &'a str) -> BoxFuture<'a, Result<AccessTokenVerdict, Fault>>;
    /// The public keys that verify the tokens this service issues, the one
    /// that signs and the ones that signed before and still verify
    /// (rotation): what a third party needs to verify without being able
    /// to issue.
    fn verification_keys(&self) -> BoxFuture<'_, Result<Vec<VerificationKey>, Fault>>;
}
