use super::super::super::commands::authenticate_account::{
    AuthenticateAccountCommand, AuthenticateAccountError, AuthenticateAccountResponse,
};
use kernel::{BoxFuture, Failure};

pub trait AuthenticateAccountUseCase: Send + Sync {
    fn execute(
        &self,
        command: AuthenticateAccountCommand,
    ) -> BoxFuture<'_, Result<AuthenticateAccountResponse, Failure<AuthenticateAccountError>>>;
}
