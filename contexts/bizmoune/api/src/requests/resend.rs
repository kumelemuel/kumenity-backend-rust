use bizmoune_application::commands::resend_verification_code::ResendVerificationCodeCommand;
use serde::Deserialize;

/// The account is named by its email, as in `VerifyAccountHttpRequest`.
#[derive(Debug, Deserialize)]
pub struct ResendVerificationCodeHttpRequest {
    pub email: String,
}

impl From<ResendVerificationCodeHttpRequest> for ResendVerificationCodeCommand {
    fn from(req: ResendVerificationCodeHttpRequest) -> Self {
        ResendVerificationCodeCommand { email: req.email }
    }
}
