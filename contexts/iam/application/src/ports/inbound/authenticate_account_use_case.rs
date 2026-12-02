use super::super::super::commands::authenticate_account::{
    AuthenticateAccountCommand, AuthenticateAccountError, AuthenticateAccountResponse,
};
use shared::{BoxFuture, Failure};

pub trait AuthenticateAccountUseCase: Send + Sync {
    fn execute(
        &self,
        command: AuthenticateAccountCommand,
    ) -> BoxFuture<'_, Result<AuthenticateAccountResponse, Failure<AuthenticateAccountError>>>;
}
