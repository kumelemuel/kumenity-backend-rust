use bizmoune_application::queries::identify_account::IdentifyAccountResponse;
use serde::Serialize;

#[derive(Serialize)]
pub struct IdentifyAccountHttpResponse {
    pub username: String,
    pub status: String,
}

impl From<IdentifyAccountResponse> for IdentifyAccountHttpResponse {
    fn from(dto: IdentifyAccountResponse) -> Self {
        Self {
            username: dto.username,
            status: dto.status,
        }
    }
}
