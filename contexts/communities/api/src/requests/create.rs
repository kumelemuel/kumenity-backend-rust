use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CreateCommunityHttpRequest {
    pub slug: String,
    pub name: String,
    pub is_public: bool,
}
