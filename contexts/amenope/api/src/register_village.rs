use super::{
    AmenopeApi, codes, requests::register::RegisterVillageHttpRequest,
    responses::registered::RegisterVillageHttpResponse,
};
use amenope_application::{
    commands::register_village::{
        RegisterVillageCommand, RegisterVillageError, RegisterVillageField,
        RegisterVillageResource, RegistrantRejection,
    },
    errors::{conflict::Conflict, validation::Validation},
};
use axum::{
    Extension, Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use edge_http::{AuthenticatedAccount, Problem, unexpected};
use kernel::Failure;

/// `POST /communities/create`.
pub async fn register(
    State(api): State<AmenopeApi>,
    identity: Option<Extension<AuthenticatedAccount>>,
    Json(request): Json<RegisterVillageHttpRequest>,
) -> Response {
    // Without the auth middleware there is no identity: 401, not a 500
    // for a missing extension (ERR-4.8).
    let Some(Extension(identity)) = identity else {
        return Problem::unauthorized().into_response();
    };

    // The caller's identity goes inside the command (HEX-4).
    let command = RegisterVillageCommand {
        registrant_id: identity.account_id,
        slug: request.slug,
        name: request.name,
        is_public: request.is_public,
    };

    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match api.register_village.execute(command).await {
        Ok(result) => (
            StatusCode::OK,
            Json(RegisterVillageHttpResponse::from(result)),
        )
            .into_response(),
        Err(Failure::Expected(error)) => match error {
            RegisterVillageError::Validation(leaf) => validation(leaf),
            RegisterVillageError::Conflict(leaf) => conflict(leaf),
        },
        Err(Failure::Unexpected(fault)) => unexpected(&fault, api.faults.as_ref())
            .with_code(codes::INTERNAL_ERROR)
            .into_response(),
    }
}

/// One helper per leaf (ERR-4). One code per field, and per reason when the
/// field has several, with no wildcard: a field the edge does not know does
/// not compile. The registrant keeps the `IDENTITY_` codes of `bizmoune` (D2 a).
fn validation(leaf: Validation<RegisterVillageField>) -> Response {
    let (code, message) = match leaf.field {
        RegisterVillageField::Slug => (
            codes::COMMUNITIES_INVALID_COMMUNITY_SLUG,
            codes::COMMUNITIES_INVALID_COMMUNITY_SLUG_MESSAGE,
        ),
        RegisterVillageField::Name => (
            codes::COMMUNITIES_INVALID_COMMUNITY_NAME,
            codes::COMMUNITIES_INVALID_COMMUNITY_NAME_MESSAGE,
        ),
        RegisterVillageField::Registrant(RegistrantRejection::Nil) => (
            codes::IDENTITY_INVALID_ACCOUNT_ID,
            codes::IDENTITY_INVALID_ACCOUNT_ID_MESSAGE,
        ),
        RegisterVillageField::Registrant(RegistrantRejection::WrongFormat) => (
            codes::IDENTITY_INVALID_ACCOUNT_ID_FORMAT,
            codes::IDENTITY_INVALID_ACCOUNT_ID_FORMAT_MESSAGE,
        ),
    };
    Problem::validation(message).with_code(code).into_response()
}

fn conflict(leaf: Conflict<RegisterVillageResource>) -> Response {
    let (code, message) = match leaf.resource {
        RegisterVillageResource::Slug => (
            codes::COMMUNITIES_SLUG_ALREADY_EXISTS,
            codes::COMMUNITIES_SLUG_ALREADY_EXISTS_MESSAGE,
        ),
    };
    Problem::conflict(message).with_code(code).into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{SpyFaultReporterAdapter, assert_problem, assert_unexpected_problem},
        *,
    };
    use amenope_application::{
        commands::register_village::RegisterVillageResponse,
        ports::inbound::register_village_use_case::RegisterVillageUseCase, testing::block_on,
    };
    use kernel::{BoxFuture, Fault};
    use std::{
        future::ready,
        sync::{Arc, Mutex},
    };

    const REGISTRANT: &str = "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60";

    /// Always answers the same failure.
    struct StubRegisterVillageUseCase(fn() -> Failure<RegisterVillageError>);

    impl RegisterVillageUseCase for StubRegisterVillageUseCase {
        fn execute(
            &self,
            _command: RegisterVillageCommand,
        ) -> BoxFuture<'_, Result<RegisterVillageResponse, Failure<RegisterVillageError>>> {
            Box::pin(ready(Err((self.0)())))
        }
    }

    /// Records the registrant of the command it receives and creates it.
    #[derive(Default)]
    struct SpyRegisterVillageUseCase {
        registrant_ids: Mutex<Vec<String>>,
    }

    impl RegisterVillageUseCase for SpyRegisterVillageUseCase {
        fn execute(
            &self,
            command: RegisterVillageCommand,
        ) -> BoxFuture<'_, Result<RegisterVillageResponse, Failure<RegisterVillageError>>> {
            self.registrant_ids
                .lock()
                .expect("invariante: mutex sin envenenar")
                .push(command.registrant_id);
            Box::pin(ready(Ok(RegisterVillageResponse {
                id: "c0ffee00-0000-4000-8000-000000000000".to_string(),
                name: command.name,
                slug: command.slug,
            })))
        }
    }

    fn call(use_case: Arc<dyn RegisterVillageUseCase>) -> Response {
        call_reporting_to(use_case, Arc::new(SpyFaultReporterAdapter::default()))
    }

    fn call_reporting_to(
        use_case: Arc<dyn RegisterVillageUseCase>,
        faults: Arc<SpyFaultReporterAdapter>,
    ) -> Response {
        let identity = AuthenticatedAccount {
            account_id: REGISTRANT.to_string(),
        };
        let request = RegisterVillageHttpRequest {
            slug: "rustaceans".to_string(),
            name: "Rustaceans".to_string(),
            is_public: true,
        };
        let api = AmenopeApi {
            register_village: use_case,
            faults,
        };
        block_on(register(
            State(api),
            Some(Extension(identity)),
            Json(request),
        ))
    }

    fn respond(outcome: fn() -> Failure<RegisterVillageError>) -> Response {
        call(Arc::new(StubRegisterVillageUseCase(outcome)))
    }

    #[test]
    fn the_identity_subject_is_the_owner_of_the_command() {
        let spy = Arc::new(SpyRegisterVillageUseCase::default());

        let response = call(spy.clone());

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            *spy.registrant_ids
                .lock()
                .expect("invariante: mutex sin envenenar"),
            [REGISTRANT]
        );
    }

    #[test]
    fn a_fault_returns_500_with_the_unexpected_problem() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = call_reporting_to(
            Arc::new(StubRegisterVillageUseCase(|| {
                Failure::Unexpected(Fault::new("db.internal:5432 refused"))
            })),
            faults.clone(),
        );

        assert_unexpected_problem(response);
        assert_eq!(
            faults.reported(),
            vec!["db.internal:5432 refused".to_string()]
        );
    }

    #[test]
    fn a_slug_validation_returns_400_communities_invalid_community_slug() {
        assert_problem(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterVillageField::Slug,
                })
            }),
            StatusCode::BAD_REQUEST,
            "COMMUNITIES_INVALID_COMMUNITY_SLUG",
            "Please enter a valid community slug.",
        );
    }

    #[test]
    fn a_name_validation_returns_400_communities_invalid_community_name() {
        assert_problem(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterVillageField::Name,
                })
            }),
            StatusCode::BAD_REQUEST,
            "COMMUNITIES_INVALID_COMMUNITY_NAME",
            "Please enter a valid community name.",
        );
    }

    #[test]
    fn a_slug_conflict_returns_409_communities_slug_already_exists() {
        assert_problem(
            respond(|| {
                Failure::expected(Conflict {
                    resource: RegisterVillageResource::Slug,
                })
            }),
            StatusCode::CONFLICT,
            "COMMUNITIES_SLUG_ALREADY_EXISTS",
            "This community slug is already in use.",
        );
    }

    #[test]
    fn a_nil_owner_returns_400_identity_invalid_account_id() {
        assert_problem(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterVillageField::Registrant(RegistrantRejection::Nil),
                })
            }),
            StatusCode::BAD_REQUEST,
            "IDENTITY_INVALID_ACCOUNT_ID",
            "The account ID is invalid.",
        );
    }

    #[test]
    fn a_malformed_owner_returns_400_identity_invalid_account_id_format() {
        assert_problem(
            respond(|| {
                Failure::expected(Validation {
                    field: RegisterVillageField::Registrant(RegistrantRejection::WrongFormat),
                })
            }),
            StatusCode::BAD_REQUEST,
            "IDENTITY_INVALID_ACCOUNT_ID_FORMAT",
            "The account ID format is invalid.",
        );
    }
}
