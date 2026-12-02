use super::super::super::commands::register_account::{
    RegisterAccountCommand, RegisterAccountError, RegisterAccountResponse,
};
use kernel::{BoxFuture, Failure};

pub trait RegisterAccountUseCase: Send + Sync {
    fn execute(
        &self,
        command: RegisterAccountCommand,
    ) -> BoxFuture<'_, Result<RegisterAccountResponse, Failure<RegisterAccountError>>>;
}
