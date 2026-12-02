use super::{
    codes, requests::sign_in::AuthenticateAccountHttpRequest,
    responses::signed_in::AuthenticateAccountHttpResponse,
};
use axum::{
    Json,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use edge_http::{Problem, unexpected};
use iam_application::{
    commands::authenticate_account::{AuthenticateAccountCommand, AuthenticateAccountError},
    errors::{cannot_authenticate::CannotAuthenticate, login_failed::LoginFailed},
    ports::inbound::authenticate_account_use_case::AuthenticateAccountUseCase,
};
use kernel::{Failure, FaultReporter};
use std::sync::Arc;

/// `POST /auth/authenticate`.
pub async fn authenticate(
    State((use_case, faults)): State<(Arc<dyn AuthenticateAccountUseCase>, Arc<dyn FaultReporter>)>,
    Json(request): Json<AuthenticateAccountHttpRequest>,
) -> Response {
    // Exhaustive `fold` of the contract into the transport (ERR-4.5).
    match use_case
        .execute(AuthenticateAccountCommand::from(request))
        .await
    {
        Ok(response) => (
            StatusCode::OK,
            Json(AuthenticateAccountHttpResponse::from(response)),
        )
            .into_response(),
        Err(Failure::Expected(error)) => match error {
            AuthenticateAccountError::LoginFailed(leaf) => login_failed(leaf),
            AuthenticateAccountError::CannotAuthenticate(leaf) => cannot_authenticate(leaf),
        },
        Err(Failure::Unexpected(fault)) => unexpected(&fault, faults.as_ref())
            .with_code(codes::INTERNAL_ERROR)
            .into_response(),
    }
}

/// One helper per leaf (ERR-4).
fn login_failed(_leaf: LoginFailed) -> Response {
    Problem::unauthorized()
        .with_detail(codes::IAM_LOGIN_FAILED_MESSAGE)
        .with_code(codes::IAM_LOGIN_FAILED)
        .into_response()
}

fn cannot_authenticate(_leaf: CannotAuthenticate) -> Response {
    Problem::unauthorized()
        .with_detail(codes::IAM_CANNOT_AUTHENTICATE_MESSAGE)
        .with_code(codes::IAM_CANNOT_AUTHENTICATE)
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::{
        super::testing::{
            SpyFaultReporterAdapter, assert_problem, assert_unexpected_problem, body_of,
        },
        *,
    };
    use iam_application::{
        commands::authenticate_account::AuthenticateAccountResponse, testing::block_on,
    };
    use kernel::{BoxFuture, Fault};
    use std::future::ready;

    type Outcome = Result<AuthenticateAccountResponse, Failure<AuthenticateAccountError>>;

    /// Always answers the same outcome.
    struct StubAuthenticateAccountUseCase(fn() -> Outcome);

    impl AuthenticateAccountUseCase for StubAuthenticateAccountUseCase {
        fn execute(&self, _command: AuthenticateAccountCommand) -> BoxFuture<'_, Outcome> {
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
        let use_case: Arc<dyn AuthenticateAccountUseCase> =
            Arc::new(StubAuthenticateAccountUseCase(outcome));
        let request = AuthenticateAccountHttpRequest {
            username: "ana".to_string(),
            password: "s3cret-password".to_string(),
        };
        block_on(authenticate(State((use_case, faults)), Json(request)))
    }

    #[test]
    fn an_authenticated_account_returns_200_with_the_token() {
        let response = respond(|| {
            Ok(AuthenticateAccountResponse {
                token: "header.payload.signature".to_string(),
            })
        });

        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_of(response), r#"{"token":"header.payload.signature"}"#);
    }

    #[test]
    fn a_fault_returns_500_with_the_unexpected_problem() {
        let faults = Arc::new(SpyFaultReporterAdapter::default());

        let response = respond_reporting_to(
            || Err(Failure::Unexpected(Fault::new("jwt: clock overflow"))),
            faults.clone(),
        );

        assert_unexpected_problem(response);
        assert_eq!(faults.reported(), vec!["jwt: clock overflow".to_string()]);
    }

    #[test]
    fn a_login_failed_returns_401_iam_login_failed() {
        assert_problem(
            respond(|| Err(Failure::expected(LoginFailed))),
            StatusCode::UNAUTHORIZED,
            "IAM_LOGIN_FAILED",
            "The username or password is incorrect.",
        );
    }

    #[test]
    fn a_cannot_authenticate_returns_401_iam_cannot_authenticate() {
        assert_problem(
            respond(|| Err(Failure::expected(CannotAuthenticate))),
            StatusCode::UNAUTHORIZED,
            "IAM_CANNOT_AUTHENTICATE",
            "This account is not allowed to sign in at the moment.",
        );
    }
}
