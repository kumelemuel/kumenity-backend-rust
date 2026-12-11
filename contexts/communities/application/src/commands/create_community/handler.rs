use super::{
    super::super::{
        errors::{conflict::Conflict, validation::Validation},
        ports::{
            inbound::create_community_use_case::CreateCommunityUseCase,
            outbound::{
                community_repository::CommunityRepository,
                dtos::community_payloads::CommunityInsertion,
            },
        },
    },
    CreateCommunityCommand, CreateCommunityError, CreateCommunityField, CreateCommunityResource,
    CreateCommunityResponse, OwnerRejection,
};
use communities_domain::{
    errors::{
        invalid_community_name::InvalidCommunityName, invalid_community_slug::InvalidCommunitySlug,
        invalid_owner_id::InvalidOwnerId,
    },
    model::community::{
        Community, community_id::CommunityId, community_name::CommunityName,
        community_slug::CommunitySlug, owner_id::OwnerId,
    },
};
use kernel::{BoxFuture, Failure, IdGenerator};
use std::sync::Arc;

/// Orchestrates (HEX-7): builds the value objects, checks the slug for a
/// conflict, creates the community, inserts it and maps it.
///
/// The read of the slug only fails fast, in the order below; the guarantee is
/// the answer of `insert` (PER-3).
///
/// The order is fixed by `apps/server/tests/`: the slug, then its conflict
/// (`create_checks_slug_uniqueness_before_subject_format`), then the owner,
/// then the name.
pub struct CreateCommunityHandler {
    community_repository: Arc<dyn CommunityRepository>,
    id_generator: Arc<dyn IdGenerator>,
}

impl CreateCommunityHandler {
    pub fn new(
        community_repository: Arc<dyn CommunityRepository>,
        id_generator: Arc<dyn IdGenerator>,
    ) -> Self {
        Self {
            community_repository,
            id_generator,
        }
    }
}

impl CreateCommunityUseCase for CreateCommunityHandler {
    fn execute(
        &self,
        command: CreateCommunityCommand,
    ) -> BoxFuture<'_, Result<CreateCommunityResponse, Failure<CreateCommunityError>>> {
        Box::pin(async move {
            // Domain errors → flat leaf of the contract, by variant (ERR-2).
            let slug = CommunitySlug::new(command.slug).map_err(|InvalidCommunitySlug| {
                Failure::expected(Validation {
                    field: CreateCommunityField::Slug,
                })
            })?;

            // `find_by_slug` answers an Option; this use case decides that
            // existing is a conflict (ERR-1). `?` propagates the `Fault` as
            // tree B.
            if self
                .community_repository
                .find_by_slug(slug.as_str())
                .await?
                .is_some()
            {
                return Err(Failure::expected(Conflict {
                    resource: CreateCommunityResource::Slug,
                }));
            }

            let owner_id = command.owner_id.parse::<OwnerId>().map_err(|error| {
                let reason = match error {
                    InvalidOwnerId::Nil => OwnerRejection::Nil,
                    InvalidOwnerId::WrongFormat => OwnerRejection::WrongFormat,
                };
                Failure::expected(Validation {
                    field: CreateCommunityField::Owner(reason),
                })
            })?;
            let name = CommunityName::new(command.name).map_err(|InvalidCommunityName| {
                Failure::expected(Validation {
                    field: CreateCommunityField::Name,
                })
            })?;

            let community = Community::create(
                CommunityId::new(self.id_generator.next_id()),
                owner_id,
                slug,
                name,
                command.is_public,
            );

            match self.community_repository.insert(&community).await? {
                CommunityInsertion::Inserted => {}
                CommunityInsertion::SlugTaken => {
                    return Err(Failure::expected(Conflict {
                        resource: CreateCommunityResource::Slug,
                    }));
                }
            }

            Ok(CreateCommunityResponse {
                id: community.id().as_str().to_string(),
                name: community.name().as_str().to_string(),
                slug: community.slug().as_str().to_string(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::super::testing::{
            CommunityOperation, FakeCommunityAdapter, FixedIdGeneratorAdapter, block_on,
        },
        *,
    };

    type Outcome = Result<CreateCommunityResponse, Failure<CreateCommunityError>>;

    const OWNER: &str = "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60";
    const ID: &str = "com-1";

    fn valid_input() -> CreateCommunityCommand {
        with(OWNER, "Community-Test", "Community Test")
    }

    fn with(owner_id: &str, slug: &str, name: &str) -> CreateCommunityCommand {
        CreateCommunityCommand {
            owner_id: owner_id.to_string(),
            slug: slug.to_string(),
            name: name.to_string(),
            is_public: true,
        }
    }

    fn create_with(repo: Arc<FakeCommunityAdapter>, input: CreateCommunityCommand) -> Outcome {
        block_on(
            CreateCommunityHandler::new(repo, Arc::new(FixedIdGeneratorAdapter(ID))).execute(input),
        )
    }

    #[test]
    fn create_community_successfully() {
        let repo = Arc::new(FakeCommunityAdapter::empty());

        let result = create_with(repo.clone(), valid_input());

        let response = result.expect("the community is created");
        assert_eq!(response.slug, "community-test");
        assert_eq!(response.name, "Community Test");
        let saved = block_on(repo.find_by_slug("community-test"))
            .expect("invariante: el doble sano no falla")
            .expect("the community is saved");
        assert_eq!(saved.owner_id().as_str(), OWNER);
    }

    #[test]
    fn creates_with_the_generated_id() {
        let repo = Arc::new(FakeCommunityAdapter::empty());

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
            Arc::new(FakeCommunityAdapter::empty()),
            with(OWNER, "", "Community Test"),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(CreateCommunityError::Validation(
                    Validation {
                        field: CreateCommunityField::Slug
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_validation_on_invalid_name() {
        let result = create_with(
            Arc::new(FakeCommunityAdapter::empty()),
            with(OWNER, "Community-Test", ""),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(CreateCommunityError::Validation(
                    Validation {
                        field: CreateCommunityField::Name
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_conflict_on_taken_slug() {
        let repo = Arc::new(FakeCommunityAdapter::empty());
        create_with(repo.clone(), valid_input())
            .expect("the first community with this slug is created");

        let result = create_with(repo, valid_input());

        assert!(
            matches!(
                result,
                Err(Failure::Expected(CreateCommunityError::Conflict(
                    Conflict {
                        resource: CreateCommunityResource::Slug
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_when_owner_id_is_invalid() {
        let result = create_with(
            Arc::new(FakeCommunityAdapter::empty()),
            with("not-a-uuid", "Community-Test", "Community Test"),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(CreateCommunityError::Validation(
                    Validation {
                        field: CreateCommunityField::Owner(OwnerRejection::WrongFormat)
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_when_owner_id_is_nil() {
        let result = create_with(
            Arc::new(FakeCommunityAdapter::empty()),
            with(
                "00000000-0000-0000-0000-000000000000",
                "Community-Test",
                "Community Test",
            ),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(CreateCommunityError::Validation(
                    Validation {
                        field: CreateCommunityField::Owner(OwnerRejection::Nil)
                    }
                )))
            ),
            "{result:?}"
        );
    }

    /// Slug, then conflict, then owner: as
    /// `create_checks_slug_uniqueness_before_subject_format` fixes.
    #[test]
    fn fails_with_conflict_on_taken_slug_before_checking_the_owner() {
        let repo = Arc::new(FakeCommunityAdapter::empty());
        create_with(repo.clone(), valid_input())
            .expect("the first community with this slug is created");

        let result = create_with(repo, with("not-a-uuid", "Community-Test", "Community Test"));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(CreateCommunityError::Conflict(
                    Conflict {
                        resource: CreateCommunityResource::Slug
                    }
                )))
            ),
            "{result:?}"
        );
    }

    /// The owner, then the name: the order of today.
    #[test]
    fn fails_when_owner_id_is_invalid_before_validating_the_name() {
        let result = create_with(
            Arc::new(FakeCommunityAdapter::empty()),
            with("not-a-uuid", "Community-Test", ""),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(CreateCommunityError::Validation(
                    Validation {
                        field: CreateCommunityField::Owner(OwnerRejection::WrongFormat)
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_unexpected_when_find_by_slug_fails() {
        let repo =
            Arc::new(FakeCommunityAdapter::empty().failing_on(CommunityOperation::FindBySlug));

        let result = create_with(repo, valid_input());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    #[test]
    fn fails_with_unexpected_when_insert_fails() {
        let repo = Arc::new(FakeCommunityAdapter::empty().failing_on(CommunityOperation::Insert));

        let result = create_with(repo, valid_input());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    /// The read only fails fast: another creation can take the slug between
    /// the read and the insert, and the answer of `insert` decides (PER-3).
    #[test]
    fn a_slug_taken_between_the_read_and_the_insert_is_a_conflict() {
        let repo = Arc::new(FakeCommunityAdapter::empty().stale_reads());
        let with_id = |id: &'static str| {
            CreateCommunityHandler::new(repo.clone(), Arc::new(FixedIdGeneratorAdapter(id)))
        };
        block_on(with_id("com-1").execute(valid_input()))
            .expect("the first community with this slug is created");

        let result = block_on(with_id("com-2").execute(valid_input()));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(CreateCommunityError::Conflict(
                    Conflict {
                        resource: CreateCommunityResource::Slug
                    }
                )))
            ),
            "{result:?}"
        );
        assert_eq!(repo.saved().len(), 1);
    }
}
