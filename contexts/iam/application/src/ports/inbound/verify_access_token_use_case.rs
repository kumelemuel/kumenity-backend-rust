use super::super::super::queries::verify_access_token::{
    VerifyAccessTokenError, VerifyAccessTokenQuery, VerifyAccessTokenResponse,
};
use shared::{BoxFuture, Failure};

/// Verifies an access token and answers the account it was issued to
/// (HEX-4). The authentication middleware calls it for the protected routes
/// of every context.
pub trait VerifyAccessTokenUseCase: Send + Sync {
    fn execute(
        &self,
        query: VerifyAccessTokenQuery,
    ) -> BoxFuture<'_, Result<VerifyAccessTokenResponse, Failure<VerifyAccessTokenError>>>;
}
