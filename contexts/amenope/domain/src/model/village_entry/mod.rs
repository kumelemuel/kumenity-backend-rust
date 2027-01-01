pub mod registrant_id;
pub mod village_id;
pub mod village_name;
pub mod village_slug;

use self::{
    registrant_id::RegistrantId, village_id::VillageId, village_name::VillageName,
    village_slug::VillageSlug,
};

#[derive(Debug, Clone)]
pub struct VillageEntry {
    id: VillageId,
    registrant_id: RegistrantId,
    slug: VillageSlug,
    name: VillageName,
    public: bool,
    /// Con qué versión se cargó (D26): `save` solo guarda si sigue siendo la
    /// del almacén. Un alta nace con 0.
    version: u64,
}

impl VillageEntry {
    pub fn create(
        id: VillageId,
        registrant_id: RegistrantId,
        slug: VillageSlug,
        name: VillageName,
        public: bool,
    ) -> Self {
        Self {
            id,
            registrant_id,
            slug,
            name,
            public,
            version: 0,
        }
    }

    /// Reconstituye una entrada ya guardada, desde sus value objects (lo
    /// usa un adaptador de persistencia). No es un alta: no aplica las reglas
    /// de creación. Recibe la versión con la que se guardó (D26).
    pub fn restore(
        id: VillageId,
        registrant_id: RegistrantId,
        slug: VillageSlug,
        name: VillageName,
        public: bool,
        version: u64,
    ) -> Self {
        Self {
            id,
            registrant_id,
            slug,
            name,
            public,
            version,
        }
    }

    pub fn id(&self) -> &VillageId {
        &self.id
    }

    pub fn registrant_id(&self) -> &RegistrantId {
        &self.registrant_id
    }

    pub fn slug(&self) -> &VillageSlug {
        &self.slug
    }

    pub fn name(&self) -> &VillageName {
        &self.name
    }

    pub fn is_public(&self) -> bool {
        self.public
    }

    /// La versión con la que se cargó (D26). Subirla al guardar es del
    /// almacén: el agregado nunca la cambia.
    pub fn version(&self) -> u64 {
        self.version
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_keeps_every_field() {
        let registrant = "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60"
            .parse::<RegistrantId>()
            .expect("invariante: dueño de prueba válido");
        let slug = VillageSlug::new("rust-chile".into()).expect("invariante: slug válido");
        let name = VillageName::new("Rust Chile".into()).expect("invariante: nombre válido");

        let village_entry = VillageEntry::restore(
            VillageId::new("c-1".into()),
            registrant.clone(),
            slug.clone(),
            name.clone(),
            false,
            7,
        );

        assert_eq!(village_entry.id().as_str(), "c-1");
        assert_eq!(village_entry.registrant_id(), &registrant);
        assert_eq!(village_entry.slug(), &slug);
        assert_eq!(village_entry.name(), &name);
        assert!(!village_entry.is_public());
        assert_eq!(village_entry.version(), 7);
    }

    /// D26: un alta nace con la versión 0.
    #[test]
    fn create_starts_at_version_zero() {
        let village_entry = VillageEntry::create(
            VillageId::new("c-1".into()),
            "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60"
                .parse::<RegistrantId>()
                .expect("invariante: dueño de prueba válido"),
            VillageSlug::new("rust-chile".into()).expect("invariante: slug válido"),
            VillageName::new("Rust Chile".into()).expect("invariante: nombre válido"),
            true,
        );

        assert_eq!(village_entry.version(), 0);
    }
}
