use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct RegisterVillageHttpRequest {
    pub slug: String,
    pub name: String,
    pub is_public: bool,
}
