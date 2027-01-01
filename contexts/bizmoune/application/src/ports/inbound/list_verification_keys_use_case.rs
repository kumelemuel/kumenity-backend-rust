use super::super::super::queries::list_verification_keys::{
    ListVerificationKeysError, ListVerificationKeysQuery, ListVerificationKeysResponse,
};
use kernel::{BoxFuture, Failure};

/// Lists the public keys that verify the access tokens of `bizmoune`
/// (HEX-4): the JWKS of the `oasis` publishes them.
pub trait ListVerificationKeysUseCase: Send + Sync {
    fn execute(
        &self,
        query: ListVerificationKeysQuery,
    ) -> BoxFuture<'_, Result<ListVerificationKeysResponse, Failure<ListVerificationKeysError>>>;
}
