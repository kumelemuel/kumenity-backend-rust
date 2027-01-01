use super::super::super::queries::identify_account::{
    IdentifyAccountError, IdentifyAccountQuery, IdentifyAccountResponse,
};
use kernel::{BoxFuture, Failure};

pub trait IdentifyAccountUseCase: Send + Sync {
    fn execute(
        &self,
        query: IdentifyAccountQuery,
    ) -> BoxFuture<'_, Result<IdentifyAccountResponse, Failure<IdentifyAccountError>>>;
}
