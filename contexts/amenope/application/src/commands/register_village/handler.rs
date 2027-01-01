use super::{
    super::super::{
        errors::{conflict::Conflict, validation::Validation},
        ports::{
            inbound::register_village_use_case::RegisterVillageUseCase,
            outbound::{
                dtos::village_entry_payloads::VillageEntryInsertion,
                village_entry_repository::VillageEntryRepository,
            },
        },
    },
    RegisterVillageCommand, RegisterVillageError, RegisterVillageField, RegisterVillageResource,
    RegisterVillageResponse, RegistrantRejection,
};
use amenope_domain::{
    errors::{
        invalid_registrant_id::InvalidRegistrantId, invalid_village_name::InvalidVillageName,
        invalid_village_slug::InvalidVillageSlug,
    },
    model::village_entry::{
        VillageEntry, registrant_id::RegistrantId, village_id::VillageId,
        village_name::VillageName, village_slug::VillageSlug,
    },
};
use kernel::{BoxFuture, Failure, IdGenerator};
use std::sync::Arc;

/// Orchestrates (HEX-7): builds the value objects, checks the slug for a
/// conflict, creates the village entry, inserts it and maps it.
///
/// The read of the slug only fails fast, in the order below; the guarantee is
/// the answer of `insert` (PER-3).
///
/// The order is fixed by `apps/oasis/tests/`: the slug, then its conflict
/// (`create_checks_slug_uniqueness_before_subject_format`), then the registrant,
/// then the name.
pub struct RegisterVillageHandler {
    village_entry_repository: Arc<dyn VillageEntryRepository>,
    id_generator: Arc<dyn IdGenerator>,
}

impl RegisterVillageHandler {
    pub fn new(
        village_entry_repository: Arc<dyn VillageEntryRepository>,
        id_generator: Arc<dyn IdGenerator>,
    ) -> Self {
        Self {
            village_entry_repository,
            id_generator,
        }
    }
}

impl RegisterVillageUseCase for RegisterVillageHandler {
    fn execute(
        &self,
        command: RegisterVillageCommand,
    ) -> BoxFuture<'_, Result<RegisterVillageResponse, Failure<RegisterVillageError>>> {
        Box::pin(async move {
            // Domain errors → flat leaf of the contract, by variant (ERR-2).
            let slug = VillageSlug::new(command.slug).map_err(|InvalidVillageSlug| {
                Failure::expected(Validation {
                    field: RegisterVillageField::Slug,
                })
            })?;

            // `find_by_slug` answers an Option; this use case decides that
            // existing is a conflict (ERR-1). `?` propagates the `Fault` as
            // tree B.
            if self
                .village_entry_repository
                .find_by_slug(slug.as_str())
                .await?
                .is_some()
            {
                return Err(Failure::expected(Conflict {
                    resource: RegisterVillageResource::Slug,
                }));
            }

            let registrant_id = command
                .registrant_id
                .parse::<RegistrantId>()
                .map_err(|error| {
                    let reason = match error {
                        InvalidRegistrantId::Nil => RegistrantRejection::Nil,
                        InvalidRegistrantId::WrongFormat => RegistrantRejection::WrongFormat,
                    };
                    Failure::expected(Validation {
                        field: RegisterVillageField::Registrant(reason),
                    })
                })?;
            let name = VillageName::new(command.name).map_err(|InvalidVillageName| {
                Failure::expected(Validation {
                    field: RegisterVillageField::Name,
                })
            })?;

            let village_entry = VillageEntry::create(
                VillageId::new(self.id_generator.next_id()),
                registrant_id,
                slug,
                name,
                command.is_public,
            );

            match self.village_entry_repository.insert(&village_entry).await? {
                VillageEntryInsertion::Inserted => {}
                VillageEntryInsertion::SlugTaken => {
                    return Err(Failure::expected(Conflict {
                        resource: RegisterVillageResource::Slug,
                    }));
                }
            }

            Ok(RegisterVillageResponse {
                id: village_entry.id().as_str().to_string(),
                name: village_entry.name().as_str().to_string(),
                slug: village_entry.slug().as_str().to_string(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::super::testing::{
            FakeVillageEntryAdapter, FixedIdGeneratorAdapter, VillageEntryOperation, block_on,
        },
        *,
    };

    type Outcome = Result<RegisterVillageResponse, Failure<RegisterVillageError>>;

    const REGISTRANT: &str = "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60";
    const ID: &str = "com-1";

    fn valid_input() -> RegisterVillageCommand {
        with(REGISTRANT, "Community-Test", "Community Test")
    }

    fn with(registrant_id: &str, slug: &str, name: &str) -> RegisterVillageCommand {
        RegisterVillageCommand {
            registrant_id: registrant_id.to_string(),
            slug: slug.to_string(),
            name: name.to_string(),
            is_public: true,
        }
    }

    fn create_with(repo: Arc<FakeVillageEntryAdapter>, input: RegisterVillageCommand) -> Outcome {
        block_on(
            RegisterVillageHandler::new(repo, Arc::new(FixedIdGeneratorAdapter(ID))).execute(input),
        )
    }

    #[test]
    fn create_community_successfully() {
        let repo = Arc::new(FakeVillageEntryAdapter::empty());

        let result = create_with(repo.clone(), valid_input());

        let response = result.expect("the community is created");
        assert_eq!(response.slug, "community-test");
        assert_eq!(response.name, "Community Test");
        let saved = block_on(repo.find_by_slug("community-test"))
            .expect("invariante: el doble sano no falla")
            .expect("the community is saved");
        assert_eq!(saved.registrant_id().as_str(), REGISTRANT);
    }

    #[test]
    fn creates_with_the_generated_id() {
        let repo = Arc::new(FakeVillageEntryAdapter::empty());

        let response = create_with(repo.clone(), valid_input()).expect("the community is created");

        assert_eq!(response.id, ID);
        let saved = block_on(repo.find_by_slug("community-test"))
            .expect("invariante: el doble sano no falla")
            .expect("the community is saved");
        assert_eq!(saved.id().as_str(), ID);
    }

    #[test]
    fn fails_with_validation_on_invalid_slug() {
        let result = create_with(
            Arc::new(FakeVillageEntryAdapter::empty()),
            with(REGISTRANT, "", "Community Test"),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterVillageError::Validation(
                    Validation {
                        field: RegisterVillageField::Slug
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_validation_on_invalid_name() {
        let result = create_with(
            Arc::new(FakeVillageEntryAdapter::empty()),
            with(REGISTRANT, "Community-Test", ""),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterVillageError::Validation(
                    Validation {
                        field: RegisterVillageField::Name
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_conflict_on_taken_slug() {
        let repo = Arc::new(FakeVillageEntryAdapter::empty());
        create_with(repo.clone(), valid_input())
            .expect("the first community with this slug is created");

        let result = create_with(repo, valid_input());

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterVillageError::Conflict(
                    Conflict {
                        resource: RegisterVillageResource::Slug
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_when_owner_id_is_invalid() {
        let result = create_with(
            Arc::new(FakeVillageEntryAdapter::empty()),
            with("not-a-uuid", "Community-Test", "Community Test"),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterVillageError::Validation(
                    Validation {
                        field: RegisterVillageField::Registrant(RegistrantRejection::WrongFormat)
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_when_owner_id_is_nil() {
        let result = create_with(
            Arc::new(FakeVillageEntryAdapter::empty()),
            with(
                "00000000-0000-0000-0000-000000000000",
                "Community-Test",
                "Community Test",
            ),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterVillageError::Validation(
                    Validation {
                        field: RegisterVillageField::Registrant(RegistrantRejection::Nil)
                    }
                )))
            ),
            "{result:?}"
        );
    }

    /// Slug, then conflict, then registrant: as
    /// `create_checks_slug_uniqueness_before_subject_format` fixes.
    #[test]
    fn fails_with_conflict_on_taken_slug_before_checking_the_owner() {
        let repo = Arc::new(FakeVillageEntryAdapter::empty());
        create_with(repo.clone(), valid_input())
            .expect("the first community with this slug is created");

        let result = create_with(repo, with("not-a-uuid", "Community-Test", "Community Test"));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterVillageError::Conflict(
                    Conflict {
                        resource: RegisterVillageResource::Slug
                    }
                )))
            ),
            "{result:?}"
        );
    }

    /// The registrant, then the name: the order of today.
    #[test]
    fn fails_when_owner_id_is_invalid_before_validating_the_name() {
        let result = create_with(
            Arc::new(FakeVillageEntryAdapter::empty()),
            with("not-a-uuid", "Community-Test", ""),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterVillageError::Validation(
                    Validation {
                        field: RegisterVillageField::Registrant(RegistrantRejection::WrongFormat)
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_unexpected_when_find_by_slug_fails() {
        let repo = Arc::new(
            FakeVillageEntryAdapter::empty().failing_on(VillageEntryOperation::FindBySlug),
        );

        let result = create_with(repo, valid_input());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    #[test]
    fn fails_with_unexpected_when_insert_fails() {
        let repo =
            Arc::new(FakeVillageEntryAdapter::empty().failing_on(VillageEntryOperation::Insert));

        let result = create_with(repo, valid_input());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    /// The read only fails fast: another creation can take the slug between
    /// the read and the insert, and the answer of `insert` decides (PER-3).
    #[test]
    fn a_slug_taken_between_the_read_and_the_insert_is_a_conflict() {
        let repo = Arc::new(FakeVillageEntryAdapter::empty().stale_reads());
        let with_id = |id: &'static str| {
            RegisterVillageHandler::new(repo.clone(), Arc::new(FixedIdGeneratorAdapter(id)))
        };
        block_on(with_id("com-1").execute(valid_input()))
            .expect("the first community with this slug is created");

        let result = block_on(with_id("com-2").execute(valid_input()));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterVillageError::Conflict(
                    Conflict {
                        resource: RegisterVillageResource::Slug
                    }
                )))
            ),
            "{result:?}"
        );
        assert_eq!(repo.saved().len(), 1);
    }
}
