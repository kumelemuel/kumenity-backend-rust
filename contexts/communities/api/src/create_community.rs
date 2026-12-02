use super::{
    CommunitiesApi, api_error_http_response::ApiErrorHttpResponse, codes,
    requests::create::CreateCommunityHttpRequest, responses::created::CreateCommunityHttpResponse,
    unexpected::unexpected,
};
use axum::{
    Extension, Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use communities_application::{
    commands::create_community::{
        CreateCommunityCommand, CreateCommunityError, CreateCommunityField,
        CreateCommunityResource, OwnerRejection,
    },
    errors::{conflict::Conflict, validation::Validation},
};
use edge_http::{AuthenticatedAccount, Problem};
use kernel::Failure;

/// `POST /communities/create`.
pub async fn create(
    State(api): State<CommunitiesApi>,
    identity: Option<Extension<AuthenticatedAccount>>,
    Json(request): Json<CreateCommunityHttpRequest>,
) -> Response {
    // Without the auth middleware there is no identity: 401, not a 500
    // for a missing extension (ERR-4.8).
    let Some(Extension(identity)) = identity else {
        return Problem::unauthorized().into_response();
    };

    // The caller's identity goes inside the command (HEX-4).
    let command = CreateCommunityCommand {
        owner_id: identity.account_id,
        slug: request.slug,
        name: request.name,
        is_public: request.is_public,
    };

    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match api.create_community.execute(command).await {
        Ok(result) => (
            StatusCode::OK,
            Json(CreateCommunityHttpResponse::from(result)),
        )
            .into_response(),
        Err(Failure::Expected(error)) => match error {
            CreateCommunityError::Validation(leaf) => validation(leaf),
            CreateCommunityError::Conflict(leaf) => conflict(leaf),
        },
        Err(Failure::Unexpected(fault)) => unexpected(&fault, api.faults.as_ref()),
    }
}

/// One helper per leaf (ERR-4). One code per field, and per reason when the
/// field has several, with no wildcard: a field the edge does not know does
/// not compile. The owner keeps the `IAM_` codes of today (D2 a).
fn validation(leaf: Validation<CreateCommunityField>) -> Response {
    let (code, message) = match leaf.field {
        CreateCommunityField::Slug => (
            codes::COMMUNITIES_INVALID_COMMUNITY_SLUG,
            codes::COMMUNITIES_INVALID_COMMUNITY_SLUG_MESSAGE,
        ),
        CreateCommunityField::Name => (
            codes::COMMUNITIES_INVALID_COMMUNITY_NAME,
            codes::COMMUNITIES_INVALID_COMMUNITY_NAME_MESSAGE,
        ),
        CreateCommunityField::Owner(OwnerRejection::Nil) => (
            codes::IAM_INVALID_ACCOUNT_ID,
            codes::IAM_INVALID_ACCOUNT_ID_MESSAGE,
        ),
        CreateCommunityField::Owner(OwnerRejection::WrongFormat) => (
            codes::IAM_INVALID_ACCOUNT_ID_FORMAT,
            codes::IAM_INVALID_ACCOUNT_ID_FORMAT_MESSAGE,
        ),
    };
    error(StatusCode::BAD_REQUEST, code, message)
}

fn conflict(leaf: Conflict<CreateCommunityResource>) -> Response {
    let (code, message) = match leaf.resource {
        CreateCommunityResource::Slug => (
            codes::COMMUNITIES_SLUG_ALREADY_EXISTS,
            codes::COMMUNITIES_SLUG_ALREADY_EXISTS_MESSAGE,
        ),
    };
    error(StatusCode::CONFLICT, code, message)
}

/// Body `{code, message}` of today (until Problem Details, R30).
fn error(status: StatusCode, code: &str, message: &str) -> Response {
    let body = ApiErrorHttpResponse {
        code: code.to_string(),
        message: message.to_string(),
    };
    (status, Json(body)).into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{D7_BODY, SpyFaultReporterAdapter, body_of},
        *,
    };
    use communities_application::{
        commands::create_community::CreateCommunityResponse,
        ports::inbound::create_community_use_case::CreateCommunityUseCase, testing::block_on,
    };
    use kernel::{BoxFuture, Fault};
    use std::{
        future::ready,
        sync::{Arc, Mutex},
    };

    const OWNER: &str = "6f1c2a4e-8b3d-4c5e-9f7a-1b2c3d4e5f60";

    /// Always answers the same failure.
    struct StubCreateCommunityUseCase(fn() -> Failure<CreateCommunityError>);

    impl CreateCommunityUseCase for StubCreateCommunityUseCase {
        fn execute(
            &self,
            _command: CreateCommunityCommand,
        ) -> BoxFuture<'_, Result<CreateCommunityResponse, Failure<CreateCommunityError>>> {
            Box::pin(ready(Err((self.0)())))
        }
    }

    /// Records the owner of the command it receives and creates it.
    #[derive(Default)]
    struct SpyCreateCommunityUseCase {
        owner_ids: Mutex<Vec<String>>,
    }

    impl CreateCommunityUseCase for SpyCreateCommunityUseCase {
        fn execute(
            &self,
            command: CreateCommunityCommand,
        ) -> BoxFuture<'_, Result<CreateCommunityResponse, Failure<CreateCommunityError>>> {
            self.owner_ids
                .lock()
                .expect("invariante: mutex sin envenenar")
                .push(command.owner_id);
            Box::pin(ready(Ok(CreateCommunityResponse {
                id: "c0ffee00-0000-4000-8000-000000000000".to_string(),
                name: command.name,
                slug: command.slug,
            })))
        }
    }

    fn call(use_case: Arc<dyn CreateCommunityUseCase>) -> Response {
        call_reporting_to(use_case, Arc::new(SpyFaultReporterAdapter::default()))
    }

    fn call_reporting_to(
        use_case: Arc<dyn CreateCommunityUseCase>,
        faults: Arc<SpyFaultReporterAdapter>,
    ) -> Response {
        let identity = AuthenticatedAccount {
            account_id: OWNER.to_string(),
        };
        let request = CreateCommunityHttpRequest {
            slug: "rustaceans".to_string(),
            name: "Rustaceans".to_string(),
            is_public: true,
        };
        let api = CommunitiesApi {
            create_community: use_case,
            faults,
        };
        block_on(create(State(api), Some(Extension(identity)), Json(request)))
    }

    fn respond(outcome: fn() -> Failure<CreateCommunityError>) -> Response {
        call(Arc::new(StubCreateCommunityUseCase(outcome)))
    }

    fn assert_body(response: Response, status: StatusCode, code: &str, message: &str) {
        assert_eq!(response.status(), status);
        assert_eq!(
            body_of(response),
            format!(r#"{{"code":"{code}","message":"{message}"}}"#)
        );
    }

    #[test]
    fn the_identity_subject_is_the_owner_of_the_command() {
        let spy = Arc::new(SpyCreateCommunityUseCase::default());

        let response = call(spy.clone());

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            *spy.owner_ids
                .lock()
                .expect("invariante: mutex sin envenenar"),
            [OWNER]
        );
    }

    #[test]
    fn a_fault_returns_500_with_the_d7_body() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = call_reporting_to(
            Arc::new(StubCreateCommunityUseCase(|| {
                Failure::Unexpected(Fault::new("db.internal:5432 refused"))
            })),
            faults.clone(),
        );

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_of(response), D7_BODY);
        assert_eq!(
            faults.reported(),
            vec!["db.internal:5432 refused".to_string()]
        );
    }

    #[test]
    fn a_slug_validation_returns_400_communities_invalid_community_slug() {
        assert_body(
            respond(|| {
                Failure::expected(Validation {
                    field: CreateCommunityField::Slug,
                })
            }),
            StatusCode::BAD_REQUEST,
            "COMMUNITIES_INVALID_COMMUNITY_SLUG",
            "Please enter a valid community slug.",
        );
    }

    #[test]
    fn a_name_validation_returns_400_communities_invalid_community_name() {
        assert_body(
            respond(|| {
                Failure::expected(Validation {
                    field: CreateCommunityField::Name,
                })
            }),
            StatusCode::BAD_REQUEST,
            "COMMUNITIES_INVALID_COMMUNITY_NAME",
            "Please enter a valid community name.",
        );
    }

    #[test]
    fn a_slug_conflict_returns_409_communities_slug_already_exists() {
        assert_body(
            respond(|| {
                Failure::expected(Conflict {
                    resource: CreateCommunityResource::Slug,
                })
            }),
            StatusCode::CONFLICT,
            "COMMUNITIES_SLUG_ALREADY_EXISTS",
            "This community slug is already in use.",
        );
    }

    #[test]
    fn a_nil_owner_returns_400_iam_invalid_account_id() {
        assert_body(
            respond(|| {
                Failure::expected(Validation {
                    field: CreateCommunityField::Owner(OwnerRejection::Nil),
                })
            }),
            StatusCode::BAD_REQUEST,
            "IAM_INVALID_ACCOUNT_ID",
            "The account ID is invalid.",
        );
    }

    #[test]
    fn a_malformed_owner_returns_400_iam_invalid_account_id_format() {
        assert_body(
            respond(|| {
                Failure::expected(Validation {
                    field: CreateCommunityField::Owner(OwnerRejection::WrongFormat),
                })
            }),
            StatusCode::BAD_REQUEST,
            "IAM_INVALID_ACCOUNT_ID_FORMAT",
            "The account ID format is invalid.",
        );
    }
}
