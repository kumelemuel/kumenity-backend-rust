//! `BizmouneApi::protect` with a spy `VerifyAccessTokenUseCase` (TDD-2): the
//! middleware is tested without domain or infrastructure. The futures run
//! with `bizmoune_application::testing::block_on`: nothing here does real I/O.

use axum::{
    Extension, Router,
    body::{Body, to_bytes},
    http::{
        Request, StatusCode,
        header::{AUTHORIZATION, CONTENT_TYPE},
    },
    routing::get,
};
use bizmoune_api::{
    BizmouneApi,
    authenticate_account::AuthenticateAccountLimits,
    identify_account::IdentifyAccountLimits,
    rate_limits::{BizmouneRateLimits, RateLimiting},
    register_account::RegisterAccountLimits,
    resend_verification_code::ResendVerificationCodeLimits,
    verify_account::VerifyAccountLimits,
};
use bizmoune_application::{
    commands::{
        authenticate_account::{
            AuthenticateAccountCommand, AuthenticateAccountError, AuthenticateAccountResponse,
        },
        register_account::{RegisterAccountCommand, RegisterAccountError, RegisterAccountResponse},
        resend_verification_code::{
            ResendVerificationCodeCommand, ResendVerificationCodeError,
            ResendVerificationCodeResponse,
        },
        verify_account::{VerifyAccountCommand, VerifyAccountError, VerifyAccountResponse},
    },
    errors::unauthenticated::Unauthenticated,
    ports::inbound::{
        authenticate_account_use_case::AuthenticateAccountUseCase,
        identify_account_use_case::IdentifyAccountUseCase,
        list_verification_keys_use_case::ListVerificationKeysUseCase,
        register_account_use_case::RegisterAccountUseCase,
        resend_verification_code_use_case::ResendVerificationCodeUseCase,
        verify_access_token_use_case::VerifyAccessTokenUseCase,
        verify_account_use_case::VerifyAccountUseCase,
    },
    queries::{
        identify_account::{IdentifyAccountError, IdentifyAccountQuery, IdentifyAccountResponse},
        list_verification_keys::{
            ListVerificationKeysError, ListVerificationKeysQuery, ListVerificationKeysResponse,
        },
        verify_access_token::{
            VerifyAccessTokenError, VerifyAccessTokenQuery, VerifyAccessTokenResponse,
        },
    },
    testing::block_on,
};
use edge_http::{AuthenticatedAccount, ClientIpSource, RateLimit, testing::FakeRateLimiterAdapter};
use kernel::{BoxFuture, Failure, Fault, FaultReporter};
use std::{
    future::ready,
    num::NonZeroU32,
    sync::{Arc, Mutex},
};
use tower::ServiceExt;

/// Body of the 500 (D14): all the client sees of a `Fault`, without `detail`.
const UNEXPECTED_PROBLEM: &str = r#"{"type":"/problems/unexpected","title":"Unexpected error","status":500,"code":"INTERNAL_ERROR"}"#;

/// Body of every 401 of `protect` (D22).
const UNAUTHENTICATED_PROBLEM: &str = r#"{"type":"/problems/unauthorized","title":"Unauthorized","status":401,"code":"IDENTITY_UNAUTHENTICATED"}"#;

const PROBLEM_JSON: &str = "application/problem+json";

type Outcome = Result<VerifyAccessTokenResponse, Failure<VerifyAccessTokenError>>;

/// Answers a fixed outcome and records the tokens it received.
struct SpyVerifyAccessTokenUseCase {
    outcome: fn() -> Outcome,
    tokens: Mutex<Vec<String>>,
}

impl VerifyAccessTokenUseCase for SpyVerifyAccessTokenUseCase {
    fn execute(&self, query: VerifyAccessTokenQuery) -> BoxFuture<'_, Outcome> {
        self.tokens
            .lock()
            .expect("invariante: ningún test entra en pánico con el lock")
            .push(query.token);
        Box::pin(ready((self.outcome)()))
    }
}

/// Records the detail of every `Fault` it receives.
#[derive(Default)]
struct SpyFaultReporterAdapter(Mutex<Vec<String>>);

impl FaultReporter for SpyFaultReporterAdapter {
    fn report(&self, fault: &Fault) {
        self.0
            .lock()
            .expect("invariante: ningún test entra en pánico con el lock")
            .push(fault.detail().to_string());
    }
}

/// The public use cases: `protect` never reaches them.
struct StubRegisterAccountUseCase;
struct StubAuthenticateAccountUseCase;
struct StubVerifyAccountUseCase;
struct StubIdentifyAccountUseCase;
struct StubResendVerificationCodeUseCase;
struct StubListVerificationKeysUseCase;

fn unreached<T, E>() -> BoxFuture<'static, Result<T, Failure<E>>>
where
    T: Send + 'static,
    E: Send + 'static,
{
    Box::pin(ready(Err(Failure::Unexpected(Fault::new("not reached")))))
}

impl ListVerificationKeysUseCase for StubListVerificationKeysUseCase {
    fn execute(
        &self,
        _query: ListVerificationKeysQuery,
    ) -> BoxFuture<'_, Result<ListVerificationKeysResponse, Failure<ListVerificationKeysError>>>
    {
        unreached()
    }
}

impl RegisterAccountUseCase for StubRegisterAccountUseCase {
    fn execute(
        &self,
        _command: RegisterAccountCommand,
    ) -> BoxFuture<'_, Result<RegisterAccountResponse, Failure<RegisterAccountError>>> {
        unreached()
    }
}

impl AuthenticateAccountUseCase for StubAuthenticateAccountUseCase {
    fn execute(
        &self,
        _command: AuthenticateAccountCommand,
    ) -> BoxFuture<'_, Result<AuthenticateAccountResponse, Failure<AuthenticateAccountError>>> {
        unreached()
    }
}

impl VerifyAccountUseCase for StubVerifyAccountUseCase {
    fn execute(
        &self,
        _command: VerifyAccountCommand,
    ) -> BoxFuture<'_, Result<VerifyAccountResponse, Failure<VerifyAccountError>>> {
        unreached()
    }
}

impl IdentifyAccountUseCase for StubIdentifyAccountUseCase {
    fn execute(
        &self,
        _query: IdentifyAccountQuery,
    ) -> BoxFuture<'_, Result<IdentifyAccountResponse, Failure<IdentifyAccountError>>> {
        unreached()
    }
}

impl ResendVerificationCodeUseCase for StubResendVerificationCodeUseCase {
    fn execute(
        &self,
        _command: ResendVerificationCodeCommand,
    ) -> BoxFuture<'_, Result<ResendVerificationCodeResponse, Failure<ResendVerificationCodeError>>>
    {
        unreached()
    }
}

struct Sent {
    status: StatusCode,
    content_type: Option<String>,
    body: String,
    tokens: Vec<String>,
    reported: Vec<String>,
}

/// `GET /me` behind `protect`; the route answers the account it was given.
fn get_protected(outcome: fn() -> Outcome, authorization: Option<&str>) -> Sent {
    let verify_access_token = Arc::new(SpyVerifyAccessTokenUseCase {
        outcome,
        tokens: Mutex::new(Vec::new()),
    });
    let faults = Arc::new(SpyFaultReporterAdapter::default());
    let routes = Router::new().route(
        "/me",
        get(
            |Extension(account): Extension<AuthenticatedAccount>| async move { account.account_id },
        ),
    );
    let one = RateLimit::per_minute(NonZeroU32::MIN);
    let app = BizmouneApi {
        register_account: Arc::new(StubRegisterAccountUseCase),
        authenticate_account: Arc::new(StubAuthenticateAccountUseCase),
        verify_account: Arc::new(StubVerifyAccountUseCase),
        identify_account: Arc::new(StubIdentifyAccountUseCase),
        verify_access_token: verify_access_token.clone(),
        list_verification_keys: Arc::new(StubListVerificationKeysUseCase),
        resend_verification_code: Arc::new(StubResendVerificationCodeUseCase),
        faults: faults.clone(),
        // `protect` never limits: a failing limiter would show if it did.
        rate_limiting: RateLimiting {
            rate_limiter: Arc::new(FakeRateLimiterAdapter::failing()),
            client_ip: ClientIpSource::connection(),
        },
        rate_limits: BizmouneRateLimits {
            identify: IdentifyAccountLimits { per_ip: one },
            register: RegisterAccountLimits { per_ip: one },
            authenticate: AuthenticateAccountLimits {
                per_ip: one,
                per_identifier: one,
            },
            verify: VerifyAccountLimits { per_ip: one },
            resend: ResendVerificationCodeLimits {
                per_ip: one,
                per_account_per_minute: one,
                per_account_per_hour: one,
            },
        },
    }
    .protect(routes);

    let mut request = Request::get("/me");
    if let Some(value) = authorization {
        request = request.header(AUTHORIZATION, value);
    }
    let request = request.body(Body::empty()).expect("request");
    let response = block_on(app.oneshot(request)).expect("response");
    let status = response.status();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .map(|value| value.to_str().expect("ASCII content-type").to_string());
    let bytes = block_on(to_bytes(response.into_body(), usize::MAX)).expect("body");

    Sent {
        status,
        content_type,
        body: String::from_utf8(bytes.to_vec()).expect("UTF-8 body"),
        tokens: verify_access_token
            .tokens
            .lock()
            .expect("invariante: ningún test entra en pánico con el lock")
            .clone(),
        reported: faults
            .0
            .lock()
            .expect("invariante: ningún test entra en pánico con el lock")
            .clone(),
    }
}

fn alice() -> Outcome {
    Ok(VerifyAccessTokenResponse {
        account_id: "alice".to_string(),
    })
}

fn rejected() -> Outcome {
    Err(Failure::expected(Unauthenticated))
}

fn outage() -> Outcome {
    Err(Failure::Unexpected(Fault::new("jwt: misconfigured key")))
}

#[test]
fn protect_inserts_authenticated_account() {
    let sent = get_protected(alice, Some("Bearer abc.def.ghi"));

    assert_eq!(sent.status, StatusCode::OK);
    assert_eq!(sent.body, "alice");
    assert_eq!(sent.tokens, vec!["abc.def.ghi".to_string()]);
}

/// D22: the 401 carries a Problem with `IDENTITY_UNAUTHENTICATED`.
#[test]
fn protect_rejects_missing_token_with_401() {
    let sent = get_protected(alice, None);

    assert_eq!(sent.status, StatusCode::UNAUTHORIZED);
    assert_eq!(sent.content_type.as_deref(), Some(PROBLEM_JSON));
    assert_eq!(sent.body, UNAUTHENTICATED_PROBLEM);
    assert!(sent.tokens.is_empty(), "{:?}", sent.tokens);
}

/// ERR-2.14: the `Unauthenticated` variant, produced by a double.
#[test]
fn protect_rejects_an_unauthenticated_token_with_401() {
    let sent = get_protected(rejected, Some("Bearer expired"));

    assert_eq!(sent.status, StatusCode::UNAUTHORIZED);
    assert_eq!(sent.content_type.as_deref(), Some(PROBLEM_JSON));
    assert_eq!(sent.body, UNAUTHENTICATED_PROBLEM);
    assert_eq!(sent.tokens, vec!["expired".to_string()]);
}

/// Tree B: not a 401. The 500 of D14, without the detail of the `Fault`.
#[test]
fn a_fault_verifying_the_token_returns_500() {
    let sent = get_protected(outage, Some("Bearer any-token"));

    assert_eq!(sent.status, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(sent.content_type.as_deref(), Some(PROBLEM_JSON));
    assert_eq!(sent.body, UNEXPECTED_PROBLEM);
    assert_eq!(sent.reported, vec!["jwt: misconfigured key".to_string()]);
}
