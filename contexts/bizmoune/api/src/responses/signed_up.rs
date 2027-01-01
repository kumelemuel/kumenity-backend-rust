use bizmoune_application::commands::register_account::RegisterAccountResponse;
use serde::Serialize;

#[derive(Serialize)]
pub struct RegisterAccountHttpResponse {
    pub uuid: String,
    pub username: String,
    pub email: String,
}

impl From<RegisterAccountResponse> for RegisterAccountHttpResponse {
    fn from(dto: RegisterAccountResponse) -> Self {
        Self {
            uuid: dto.id,
            username: dto.username,
            email: dto.email,
        }
    }
}
