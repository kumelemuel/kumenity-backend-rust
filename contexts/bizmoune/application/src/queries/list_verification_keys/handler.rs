use super::{
    super::super::ports::{
        inbound::list_verification_keys_use_case::ListVerificationKeysUseCase,
        outbound::access_token_service::AccessTokenService,
    },
    ListVerificationKeysError, ListVerificationKeysQuery, ListVerificationKeysResponse,
    PublishedVerificationKey,
};
use kernel::{BoxFuture, Failure};
use std::sync::Arc;

/// Orchestrates (HEX-7): asks the service for its public keys and maps
/// them.
pub struct ListVerificationKeysHandler {
    access_tokens: Arc<dyn AccessTokenService>,
}

impl ListVerificationKeysHandler {
    pub fn new(access_tokens: Arc<dyn AccessTokenService>) -> Self {
        Self { access_tokens }
    }
}

impl ListVerificationKeysUseCase for ListVerificationKeysHandler {
    fn execute(
        &self,
        _query: ListVerificationKeysQuery,
    ) -> BoxFuture<'_, Result<ListVerificationKeysResponse, Failure<ListVerificationKeysError>>>
    {
        Box::pin(async move {
            // `?` propagates the `Fault` as tree B.
            let keys = self.access_tokens.verification_keys().await?;
            Ok(ListVerificationKeysResponse {
                keys: keys
                    .into_iter()
                    .map(|key| PublishedVerificationKey {
                        kid: key.kid,
                        alg: key.alg,
                        modulus: key.modulus,
                        exponent: key.exponent,
                    })
                    .collect(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::super::testing::{AccessTokenOperation, FakeAccessTokenAdapter, block_on},
        *,
    };

    fn list(
        access_tokens: FakeAccessTokenAdapter,
    ) -> Result<ListVerificationKeysResponse, Failure<ListVerificationKeysError>> {
        block_on(
            ListVerificationKeysHandler::new(Arc::new(access_tokens))
                .execute(ListVerificationKeysQuery),
        )
    }

    #[test]
    fn answers_every_key_of_the_service() {
        let result = list(FakeAccessTokenAdapter::new());

        assert_eq!(
            result.ok(),
            Some(ListVerificationKeysResponse {
                keys: vec![PublishedVerificationKey {
                    kid: FakeAccessTokenAdapter::KID.to_string(),
                    alg: "RS256".to_string(),
                    modulus: FakeAccessTokenAdapter::MODULUS.to_string(),
                    exponent: FakeAccessTokenAdapter::EXPONENT.to_string(),
                }],
            })
        );
    }

    #[test]
    fn fails_with_unexpected_when_the_service_fails() {
        let result =
            list(FakeAccessTokenAdapter::new().failing_on(AccessTokenOperation::VerificationKeys));

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }
}
