//! Characterization of the account lifecycle through the inbound use-case
//! ports, wired with the real production adapters (in-memory repository and
//! outbox, Argon2 hasher, AES-GCM sealing, JWT service) and the dispatcher of
//! the outbox with its subscriber, the same way the composition root does it.
//! The code reaches the delivery from the outbox (D48), once the dispatcher
//! runs.
//!
//! The HTTP API cannot reach the happy path because the verification code is
//! random and only delivered out of band. Here the repository stands in for
//! that channel: it is the only place the test looks past the ports.

use bizmoune_application::{
    commands::{
        authenticate_account::{
            AuthenticateAccountCommand, AuthenticateAccountError, AuthenticateAccountHandler,
        },
        register_account::{RegisterAccountCommand, RegisterAccountHandler},
        resend_verification_code::{ResendVerificationCodeCommand, ResendVerificationCodeHandler},
        verify_account::{
            VerifyAccountCommand, VerifyAccountError, VerifyAccountHandler, VerifyAccountResponse,
        },
    },
    ports::{
        inbound::{
            authenticate_account_use_case::AuthenticateAccountUseCase,
            identify_account_use_case::IdentifyAccountUseCase,
            register_account_use_case::RegisterAccountUseCase,
            resend_verification_code_use_case::ResendVerificationCodeUseCase,
            verify_account_use_case::VerifyAccountUseCase,
        },
        outbound::{
            access_token_service::AccessTokenService, account_repository::AccountRepository,
            dtos::access_token_payloads::AccessTokenVerdict,
            password_hashing_service::PasswordHashingService,
            verification_code_hashing_service::VerificationCodeHashingService,
        },
    },
    queries::identify_account::{IdentifyAccountHandler, IdentifyAccountQuery},
    subscribers::deliver_verification_code::DeliverVerificationCodeSubscriber,
    testing::{FakeClockAdapter, SpyFaultReporterAdapter, SpyVerificationCodeDeliveryAdapter},
    workflows::issue_verification_code::IssueVerificationCodeWorkflow,
};
use bizmoune_domain::model::account::{
    account_id::AccountId, account_status::AccountStatus, code_digest::CodeDigest,
    code_validation::CodeValidation,
};
use bizmoune_infrastructure::{
    events::outbox_account_event_dispatcher::{DEFAULT_RETENTION, OutboxAccountEventDispatcher},
    persistence::in_memory::in_memory_account::InMemoryAccountAdapter,
    security::{
        aes_gcm_verification_code_sealing::AesGcmVerificationCodeSealingAdapter,
        argon2_password_hashing::Argon2PasswordHashingAdapter,
        hmac_verification_code_hashing::HmacVerificationCodeHashingAdapter,
        rand_verification_code::RandVerificationCodeAdapter,
    },
    services::jwt_access_token::{JwtAccessTokenAdapter, SigningKey, SigningKeys},
};
use kernel::{Failure, IdGenerator};
use std::{future::Future, sync::Arc, time::SystemTime};

/// Runs a future on a real, single-threaded tokio runtime, like the Argon2
/// battery: the hasher works on tokio's blocking pool, which needs one, and
/// the dispatcher bounds each event with a tokio timer (`EVENT_TIMEOUT`).
fn on_tokio<F: Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("invariante: el runtime de tokio de los tests arranca")
        .block_on(future)
}

const PASSWORD: &str = "s3cret-password";

/// Each scenario registers a single account, so a fixed id is enough. The
/// UUID adapter has its own tests in `infrastructure-uuid`.
struct FixedIdGeneratorAdapter;

impl IdGenerator for FixedIdGeneratorAdapter {
    fn next_id(&self) -> String {
        "ana-id".to_string()
    }
}

struct Bizmoune {
    repository: Arc<InMemoryAccountAdapter>,
    delivery: Arc<SpyVerificationCodeDeliveryAdapter>,
    events: OutboxAccountEventDispatcher,
    code_hasher: Arc<HmacVerificationCodeHashingAdapter>,
    jwt: Arc<JwtAccessTokenAdapter>,
    register: RegisterAccountHandler,
    resend: ResendVerificationCodeHandler,
    verify: VerifyAccountHandler,
    authenticate: AuthenticateAccountHandler,
    identify: IdentifyAccountHandler,
}

fn bizmoune() -> Bizmoune {
    let repository = Arc::new(InMemoryAccountAdapter::new());
    let hasher = Arc::new(Argon2PasswordHashingAdapter::new());
    let decoy_hash = on_tokio(hasher.hash("lifecycle-decoy")).expect("decoy hash");
    let key = SigningKey::from_pem(include_bytes!("../src/services/testdata/rsa-2048-a.pem"))
        .expect("a valid signing key");
    let kid = key.kid().to_string();
    let keys = SigningKeys::new(vec![key], &kid).expect("the active key is there");
    let jwt = Arc::new(JwtAccessTokenAdapter::new(
        keys,
        "https://oasis.example".into(),
        3600,
    ));
    let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());
    let code_hasher = Arc::new(
        HmacVerificationCodeHashingAdapter::new(b"lifecycle-verification-code-key-32b")
            .expect("a key of 32 bytes or more"),
    );
    let code_sealing = Arc::new(
        AesGcmVerificationCodeSealingAdapter::new(b"lifecycle-outbox-key-of-32-bytes-or-more")
            .expect("a key of 32 bytes or more"),
    );
    let clock = Arc::new(FakeClockAdapter::at(SystemTime::now()));
    let code_issuance = Arc::new(IssueVerificationCodeWorkflow::new(
        Arc::new(RandVerificationCodeAdapter),
        code_hasher.clone(),
        code_sealing.clone(),
        clock.clone(),
    ));
    let events = OutboxAccountEventDispatcher::new(
        Arc::new(repository.outbox()),
        vec![Arc::new(DeliverVerificationCodeSubscriber::new(
            code_sealing,
            delivery.clone(),
            clock.clone(),
        ))],
        clock.clone(),
        Arc::new(SpyFaultReporterAdapter::new()),
        DEFAULT_RETENTION,
    );
    Bizmoune {
        register: RegisterAccountHandler::new(
            repository.clone(),
            hasher.clone(),
            Arc::new(FixedIdGeneratorAdapter),
            code_issuance.clone(),
        ),
        resend: ResendVerificationCodeHandler::new(repository.clone(), code_issuance),
        verify: VerifyAccountHandler::new(repository.clone(), code_hasher.clone(), clock),
        authenticate: AuthenticateAccountHandler::new(
            repository.clone(),
            hasher,
            jwt.clone(),
            decoy_hash,
        ),
        identify: IdentifyAccountHandler::new(repository.clone()),
        repository,
        delivery,
        events,
        code_hasher,
        jwt,
    }
}

impl Bizmoune {
    fn register_ana(&self) -> String {
        on_tokio(self.register.execute(RegisterAccountCommand {
            username: "ana".into(),
            email: "ana@example.com".into(),
            password: PASSWORD.into(),
        }))
        .expect("register")
        .id
    }

    /// The last verification code delivered to `email`: what the user
    /// reads in the email. The repository only keeps its digest (D24).
    fn delivered_code(&self, email: &str) -> u32 {
        on_tokio(self.events.dispatch_due()).expect("the outbox answers");
        self.delivery
            .deliveries()
            .into_iter()
            .rev()
            .find_map(|(to, code)| (to == email).then_some(code))
            .expect("a code was delivered to the email")
    }

    /// The stored account's id and the digest it keeps.
    fn stored_digest(&self, email: &str) -> (AccountId, CodeDigest) {
        let account = on_tokio(self.repository.find_by_email(email))
            .expect("repository answers")
            .expect("account was registered");
        match *account.status() {
            AccountStatus::Registered { pending } => (account.id().clone(), *pending.digest()),
            other => panic!("account is not pending verification: {other:?}"),
        }
    }

    fn resend_to_ana(&self) {
        on_tokio(self.resend.execute(ResendVerificationCodeCommand {
            email: "ana@example.com".into(),
        }))
        .expect("resend");
    }

    fn verify_with(&self, code: u32) -> Result<VerifyAccountResponse, Failure<VerifyAccountError>> {
        on_tokio(self.verify.execute(VerifyAccountCommand {
            email: "ana@example.com".into(),
            code,
        }))
    }

    fn sign_in(&self, password: &str) -> Result<String, Failure<AuthenticateAccountError>> {
        on_tokio(self.authenticate.execute(AuthenticateAccountCommand {
            username: "ana".into(),
            password: password.into(),
        }))
        .map(|r| r.token)
    }

    fn status_of(&self, identify: &str) -> String {
        on_tokio(self.identify.execute(IdentifyAccountQuery {
            identify: identify.into(),
        }))
        .expect("account can be identified")
        .status
    }
}

/// D24: the repository keeps the HMAC of the delivered code, never the code.
#[test]
fn the_account_keeps_the_hmac_of_the_delivered_code() {
    let bizmoune = bizmoune();
    bizmoune.register_ana();
    let code = bizmoune.delivered_code("ana@example.com");

    let (id, stored) = bizmoune.stored_digest("ana@example.com");

    let expected = on_tokio(bizmoune.code_hasher.hash(
        &id,
        &CodeValidation::new(code).expect("a delivered code is in range"),
    ))
    .expect("the HMAC adapter answers");

    assert_eq!(stored, expected);
    let code_bytes = code.to_string();
    let stored_text = String::from_utf8_lossy(stored.as_bytes());
    assert!(
        !stored_text.contains(&code_bytes),
        "the code is not stored in clear"
    );
}

/// D24: the resent code is hashed for the same account the verification
/// checks, with the real HMAC: it confirms.
#[test]
fn a_resent_code_verifies_the_account() {
    let bizmoune = bizmoune();
    bizmoune.register_ana();
    bizmoune.resend_to_ana();
    let resent = bizmoune.delivered_code("ana@example.com");

    bizmoune
        .verify_with(resent)
        .expect("the resent code confirms");

    assert_eq!(bizmoune.status_of("ana"), "active");
}

#[test]
fn verified_account_signs_in_with_a_token_whose_subject_is_the_account_id() {
    let bizmoune = bizmoune();
    let account_id = bizmoune.register_ana();
    let code = bizmoune.delivered_code("ana@example.com");

    bizmoune.verify_with(code).expect("verify");
    let token = bizmoune.sign_in(PASSWORD).expect("sign in");

    assert_eq!(bizmoune.status_of("ana"), "active");
    assert_eq!(
        on_tokio(bizmoune.jwt.verify(&token)).unwrap(),
        AccessTokenVerdict::Valid { account_id }
    );
}

#[test]
fn verification_code_is_six_digits() {
    let bizmoune = bizmoune();
    bizmoune.register_ana();

    let code = bizmoune.delivered_code("ana@example.com");

    assert!((100_000..=999_999).contains(&code), "code: {code}");
}

#[test]
fn verifying_twice_fails_with_already_verified() {
    let bizmoune = bizmoune();
    bizmoune.register_ana();
    let code = bizmoune.delivered_code("ana@example.com");
    bizmoune.verify_with(code).unwrap();

    let error = bizmoune.verify_with(code).unwrap_err();

    assert!(
        matches!(
            error,
            Failure::Expected(VerifyAccountError::AlreadyVerified(_))
        ),
        "{error:?}"
    );
    assert_eq!(bizmoune.status_of("ana"), "active");
}

#[test]
fn wrong_code_keeps_account_registered_and_unable_to_sign_in() {
    let bizmoune = bizmoune();
    bizmoune.register_ana();
    let code = bizmoune.delivered_code("ana@example.com");
    let wrong = if code == 100_000 { 100_001 } else { 100_000 };

    let error = bizmoune.verify_with(wrong).unwrap_err();

    assert!(
        matches!(
            error,
            Failure::Expected(VerifyAccountError::WrongVerificationCode(_))
        ),
        "{error:?}"
    );
    assert_eq!(bizmoune.status_of("ana"), "registered");
    let sign_in = bizmoune.sign_in(PASSWORD).unwrap_err();
    assert!(
        matches!(
            sign_in,
            Failure::Expected(AuthenticateAccountError::AuthenticationNotAllowed(_))
        ),
        "{sign_in:?}"
    );
    // The original code still works after a failed attempt.
    bizmoune
        .verify_with(code)
        .expect("verify with the right code");
}

#[test]
fn verified_account_with_wrong_password_fails_with_sign_in_failed() {
    let bizmoune = bizmoune();
    bizmoune.register_ana();
    bizmoune
        .verify_with(bizmoune.delivered_code("ana@example.com"))
        .unwrap();

    let error = bizmoune.sign_in("wrong-password").unwrap_err();

    assert!(
        matches!(
            error,
            Failure::Expected(AuthenticateAccountError::SignInFailed(_))
        ),
        "{error:?}"
    );
}

#[test]
fn password_is_not_stored_in_plain_text() {
    let bizmoune = bizmoune();
    bizmoune.register_ana();

    let account = on_tokio(bizmoune.repository.find_by_email("ana@example.com"))
        .unwrap()
        .unwrap();

    assert_ne!(account.password().value(), PASSWORD);
}
