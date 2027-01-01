use super::super::super::queries::list_verification_keys::{
    ListVerificationKeysQuery, ListVerificationKeysResponse,
};
use kernel::{BoxFuture, Fault};

/// Lists the public keys that verify the access tokens of `bizmoune`
/// (HEX-4): the JWKS of the `oasis` publishes them. Without tree A
/// (ERR-1): only the `Fault` of the port.
pub trait ListVerificationKeysUseCase: Send + Sync {
    fn execute(
        &self,
        query: ListVerificationKeysQuery,
    ) -> BoxFuture<'_, Result<ListVerificationKeysResponse, Fault>>;
}
