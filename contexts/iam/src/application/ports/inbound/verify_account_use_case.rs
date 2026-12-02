use super::super::super::commands::verify_account::{
    VerifyAccountCommand, VerifyAccountError, VerifyAccountResponse,
};
use shared::{BoxFuture, Failure};

pub trait VerifyAccountUseCase: Send + Sync {
    fn execute(
        &self,
        command: VerifyAccountCommand,
    ) -> BoxFuture<'_, Result<VerifyAccountResponse, Failure<VerifyAccountError>>>;
}
