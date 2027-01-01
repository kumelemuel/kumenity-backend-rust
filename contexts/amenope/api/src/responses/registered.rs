use amenope_application::commands::register_village::RegisterVillageResponse;
use serde::Serialize;

#[derive(Serialize)]
pub struct RegisterVillageHttpResponse {
    pub id: String,
    pub name: String,
    pub slug: String,
}

impl From<RegisterVillageResponse> for RegisterVillageHttpResponse {
    fn from(dto: RegisterVillageResponse) -> Self {
        Self {
            id: dto.id,
            name: dto.name,
            slug: dto.slug,
        }
    }
}
