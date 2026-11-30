use crate::application::commands::register_account::{
    RegisterAccountCommand, RegisterAccountError, RegisterAccountResponse,
};
use shared::{BoxFuture, Failure};

pub trait RegisterAccountUseCase: Send + Sync {
    fn execute(
        &self,
        command: RegisterAccountCommand,
    ) -> BoxFuture<'_, Result<RegisterAccountResponse, Failure<RegisterAccountError>>>;
}
