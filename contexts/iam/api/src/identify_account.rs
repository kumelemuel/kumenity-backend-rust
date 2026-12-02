use super::{
    api_error_http_response::ApiErrorHttpResponse, codes,
    requests::identify::IdentifyAccountHttpRequest,
    responses::identified::IdentifyAccountHttpResponse, unexpected::unexpected,
};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use iam_application::{
    errors::not_found::NotFound,
    ports::inbound::identify_account_use_case::IdentifyAccountUseCase,
    queries::identify_account::{
        IdentifyAccountError, IdentifyAccountQuery, IdentifyAccountResource,
    },
};
use kernel::{Failure, FaultReporter};
use std::sync::Arc;

/// `POST /auth/identify`.
pub async fn identify(
    State((use_case, faults)): State<(Arc<dyn IdentifyAccountUseCase>, Arc<dyn FaultReporter>)>,
    Json(request): Json<IdentifyAccountHttpRequest>,
) -> Response {
    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match use_case.execute(IdentifyAccountQuery::from(request)).await {
        Ok(found) => (
            StatusCode::OK,
            Json(IdentifyAccountHttpResponse::from(found)),
        )
            .into_response(),
        Err(Failure::Expected(error)) => match error {
            IdentifyAccountError::NotFound(leaf) => not_found(leaf),
        },
        Err(Failure::Unexpected(fault)) => unexpected(&fault, faults.as_ref()),
    }
}

/// One helper per leaf (ERR-4), naming every variant, with no wildcard.
fn not_found(leaf: NotFound<IdentifyAccountResource>) -> Response {
    match leaf.resource {
        IdentifyAccountResource::Account => error(
            StatusCode::NOT_FOUND,
            codes::IAM_ACCOUNT_NOT_FOUND,
            codes::IAM_ACCOUNT_NOT_FOUND_MESSAGE,
        ),
    }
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
    use iam_application::{queries::identify_account::IdentifyAccountResponse, testing::block_on};
    use kernel::{BoxFuture, Fault};
    use std::future::ready;

    type Outcome = Result<IdentifyAccountResponse, Failure<IdentifyAccountError>>;

    /// Always answers the same outcome.
    struct StubIdentifyAccountUseCase(fn() -> Outcome);

    impl IdentifyAccountUseCase for StubIdentifyAccountUseCase {
        fn execute(&self, _query: IdentifyAccountQuery) -> BoxFuture<'_, Outcome> {
            Box::pin(ready((self.0)()))
        }
    }

    fn respond(outcome: fn() -> Outcome) -> Response {
        respond_reporting_to(outcome, Arc::new(SpyFaultReporterAdapter::default()))
    }

    fn respond_reporting_to(
        outcome: fn() -> Outcome,
        faults: Arc<SpyFaultReporterAdapter>,
    ) -> Response {
        let use_case: Arc<dyn IdentifyAccountUseCase> =
            Arc::new(StubIdentifyAccountUseCase(outcome));
        let request = IdentifyAccountHttpRequest {
            identify: "ana".to_string(),
        };
        block_on(identify(State((use_case, faults)), Json(request)))
    }

    #[test]
    fn an_identified_account_returns_200_with_username_and_status() {
        let response = respond(|| {
            Ok(IdentifyAccountResponse {
                username: "ana".to_string(),
                status: "active".to_string(),
            })
        });

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_of(response), r#"{"username":"ana","status":"active"}"#);
    }

    #[test]
    fn an_account_not_found_returns_404_iam_account_not_found() {
        let response = respond(|| {
            Err(Failure::expected(NotFound {
                resource: IdentifyAccountResource::Account,
            }))
        });

        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        assert_eq!(
            body_of(response),
            r#"{"code":"IAM_ACCOUNT_NOT_FOUND","message":"No account was found with the provided information."}"#
        );
    }

    #[test]
    fn a_fault_returns_500_with_the_d7_body() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = respond_reporting_to(
            || Err(Failure::Unexpected(Fault::new("db.internal:5432 refused"))),
            faults.clone(),
        );

        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_of(response), D7_BODY);
        assert_eq!(
            faults.reported(),
            vec!["db.internal:5432 refused".to_string()]
        );
    }
}
