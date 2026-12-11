pub mod community_id;
pub mod community_name;
pub mod community_slug;
pub mod owner_id;

use self::{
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

    /// Reconstituye una comunidad ya guardada, desde sus value objects (lo
    /// usa un adaptador de persistencia). No es un alta: no aplica las reglas
    /// de creación.
    pub fn restore(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_keeps_every_field() {
        let owner = "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60"
            .parse::<OwnerId>()
            .expect("invariante: dueño de prueba válido");
        let slug = CommunitySlug::new("rust-chile".into()).expect("invariante: slug válido");
        let name = CommunityName::new("Rust Chile".into()).expect("invariante: nombre válido");

        let community = Community::restore(
            CommunityId::new("c-1".into()),
            owner.clone(),
            slug.clone(),
            name.clone(),
            false,
        );

        assert_eq!(community.id().as_str(), "c-1");
        assert_eq!(community.owner_id(), &owner);
        assert_eq!(community.slug(), &slug);
        assert_eq!(community.name(), &name);
        assert!(!community.is_public());
    }
}
