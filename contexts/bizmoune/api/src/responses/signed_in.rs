use bizmoune_application::commands::authenticate_account::AuthenticateAccountResponse;
use serde::Serialize;

#[derive(Serialize)]
pub struct AuthenticateAccountHttpResponse {
    pub token: String,
}

impl From<AuthenticateAccountResponse> for AuthenticateAccountHttpResponse {
    fn from(dto: AuthenticateAccountResponse) -> Self {
        Self { token: dto.token }
    }
}
