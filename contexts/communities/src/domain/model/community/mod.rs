pub mod community_id;
pub mod community_name;
pub mod community_slug;
pub mod owner_id;

use crate::domain::model::community::{
    community_id::CommunityId, community_name::CommunityName, community_slug::CommunitySlug,
    owner_id::OwnerId,
};

#[derive(Debug, Clone)]
pub struct Community {
    id: CommunityId,
    owner_id: OwnerId,
    slug: CommunitySlug,
    name: CommunityName,
    public: bool,
}

impl Community {
    pub fn create(
        id: CommunityId,
        owner_id: OwnerId,
        slug: CommunitySlug,
        name: CommunityName,
        public: bool,
    ) -> Self {
        Self {
            id,
            owner_id,
            slug,
            name,
            public,
        }
    }

    pub fn id(&self) -> &CommunityId {
        &self.id
    }

    pub fn owner_id(&self) -> &OwnerId {
        &self.owner_id
    }

    pub fn slug(&self) -> &CommunitySlug {
        &self.slug
    }

    pub fn name(&self) -> &CommunityName {
        &self.name
    }

    pub fn is_public(&self) -> bool {
        self.public
    }
}
