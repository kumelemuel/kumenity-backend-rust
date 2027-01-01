use super::super::super::commands::resend_verification_code::{
    ResendVerificationCodeCommand, ResendVerificationCodeError, ResendVerificationCodeResponse,
};
use kernel::{BoxFuture, Failure};

pub trait ResendVerificationCodeUseCase: Send + Sync {
    fn execute(
        &self,
        command: ResendVerificationCodeCommand,
    ) -> BoxFuture<'_, Result<ResendVerificationCodeResponse, Failure<ResendVerificationCodeError>>>;
}
