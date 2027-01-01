use communities_application::commands::create_community::CreateCommunityResponse;
use serde::Serialize;

#[derive(Serialize)]
pub struct CreateCommunityHttpResponse {
    pub id: String,
    pub name: String,
    pub slug: String,
}

impl From<CreateCommunityResponse> for CreateCommunityHttpResponse {
    fn from(dto: CreateCommunityResponse) -> Self {
        Self {
            id: dto.id,
            name: dto.name,
            slug: dto.slug,
        }
    }
}
