use crate::config::{
    access_token::AccessTokenConfig, rate_limit::RateLimitConfig, store::Store,
    verification_code::VerificationCodeKey,
};
use bizmoune_api::{BizmouneApi, rate_limits::RateLimiting};
use bizmoune_application::{
    commands::{
        authenticate_account::AuthenticateAccountHandler, register_account::RegisterAccountHandler,
        resend_verification_code::ResendVerificationCodeHandler,
        verify_account::VerifyAccountHandler,
    },
    ports::outbound::{
        access_token_service::AccessTokenService, account_repository::AccountRepository,
        password_hashing_service::PasswordHashingService,
        verification_code_delivery_gateway::VerificationCodeDeliveryGateway,
        verification_code_hashing_service::VerificationCodeHashingService,
        verification_code_service::VerificationCodeService,
    },
    queries::{
        identify_account::IdentifyAccountHandler,
        list_verification_keys::ListVerificationKeysHandler,
        verify_access_token::VerifyAccessTokenHandler,
    },
    workflows::issue_verification_code::IssueVerificationCodeWorkflow,
};
use bizmoune_infrastructure::{
    persistence::in_memory::in_memory_account::InMemoryAccountAdapter,
    security::{
        argon2_password_hashing::Argon2PasswordHashingAdapter,
        hmac_verification_code_hashing::HmacVerificationCodeHashingAdapter,
        rand_verification_code::RandVerificationCodeAdapter,
    },
    services::jwt_access_token::JwtAccessTokenAdapter,
};
use bizmoune_infrastructure_postgres::PostgresAccountAdapter;
use bizmoune_infrastructure_smtp::{SmtpSettings, SmtpVerificationCodeDeliveryAdapter};
use edge_http::InMemoryRateLimiterAdapter;
use infrastructure_system::SystemClockAdapter;
use infrastructure_uuid::UuidIdGeneratorAdapter;
use kernel::{Clock, Fault, FaultReporter, IdGenerator};
use std::{
    hash::{BuildHasher, Hasher, RandomState},
    sync::Arc,
};

/// The outbound adapters of `bizmoune`. The composition root builds them
/// (`production`, with the account repository of `IDENTITY_STORE`, the SMTP
/// delivery of `SMTP_*`, the HMAC key of `VERIFICATION_CODE_KEY` and the
/// signing keys of `OASIS_SIGNING_KEYS_DIR`); a test
/// can hand in doubles instead, such as a clock it moves.
pub struct BizmouneAdapters {
    pub accounts: Arc<dyn AccountRepository>,
    pub password_hasher: Arc<dyn PasswordHashingService>,
    pub ids: Arc<dyn IdGenerator>,
    pub verification_codes: Arc<dyn VerificationCodeService>,
    pub code_hasher: Arc<dyn VerificationCodeHashingService>,
    pub code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    pub access_tokens: Arc<dyn AccessTokenService>,
    /// When a code was issued and whether it expired (D24), and the windows
    /// of the rate limits (D31).
    pub clock: Arc<dyn Clock>,
}

impl BizmouneAdapters {
    /// The production adapters around `accounts` and `code_delivery`, which
    /// the caller picks (`accounts(&store)`, `code_delivery(&smtp)`): no
    /// store nor mail server is chosen here by default.
    pub fn production(
        access_tokens: &AccessTokenConfig,
        code_key: &VerificationCodeKey,
        accounts: Arc<dyn AccountRepository>,
        code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    ) -> Self {
        // `VerificationCodeKey` only admits the 32 bytes the adapter asks.
        let code_hasher = HmacVerificationCodeHashingAdapter::new(code_key.as_bytes())
            .expect("invariante: VerificationCodeKey tiene 32 bytes o más");
        Self {
            accounts,
            code_delivery,
            password_hasher: Arc::new(Argon2PasswordHashingAdapter::new()),
            ids: Arc::new(UuidIdGeneratorAdapter),
            verification_codes: Arc::new(RandVerificationCodeAdapter),
            code_hasher: Arc::new(code_hasher),
            clock: Arc::new(SystemClockAdapter),
            access_tokens: Arc::new(JwtAccessTokenAdapter::new(
                access_tokens.keys.clone(),
                access_tokens.issuer.clone(),
                access_tokens.expiration_time,
            )),
        }
    }
}

/// The account repository of `bizmoune` for `store` (`IDENTITY_STORE`). A `Fault` here
/// is a startup failure: `main` reports it.
pub async fn accounts(store: &Store) -> Result<Arc<dyn AccountRepository>, Fault> {
    Ok(match store {
        Store::Memory => Arc::new(InMemoryAccountAdapter::new()),
        Store::Postgres { url } => Arc::new(PostgresAccountAdapter::connect(url).await?),
    })
}

/// The SMTP delivery of the verification code (`SMTP_*`, D23). Building it
/// does not connect; a sender that is not an address is a startup failure:
/// `main` reports it.
pub fn code_delivery(
    smtp: &SmtpSettings,
) -> Result<Arc<dyn VerificationCodeDeliveryGateway>, Fault> {
    Ok(Arc::new(SmtpVerificationCodeDeliveryAdapter::new(smtp)?))
}

#[cfg(test)]
impl BizmouneAdapters {
    /// Doubles of `bizmoune_application::testing`: healthy, without real I/O.
    pub(crate) fn doubles() -> Self {
        use bizmoune_application::testing::{
            FakeAccessTokenAdapter, FakeAccountAdapter, FakeClockAdapter, FixedIdGeneratorAdapter,
            FixedPasswordHashingAdapter, FixedVerificationCodeAdapter,
            SpyVerificationCodeDeliveryAdapter, SpyVerificationCodeHashingAdapter,
        };

        Self {
            accounts: Arc::new(FakeAccountAdapter::empty()),
            password_hasher: Arc::new(FixedPasswordHashingAdapter::new()),
            ids: Arc::new(FixedIdGeneratorAdapter(
                "6f1c1a9e-3a3e-4d7b-9d0c-2f5b0f6a7c11",
            )),
            verification_codes: Arc::new(FixedVerificationCodeAdapter::new(123_456)),
            code_hasher: Arc::new(SpyVerificationCodeHashingAdapter::new()),
            code_delivery: Arc::new(SpyVerificationCodeDeliveryAdapter::new()),
            access_tokens: Arc::new(FakeAccessTokenAdapter::new()),
            clock: Arc::new(FakeClockAdapter::at(std::time::SystemTime::now())),
        }
    }
}

/// Wires the use cases of `bizmoune` on `adapters` and hands them to its api,
/// with the rate limits of `rate_limits` (D31) on counters in memory, one
/// set per instance, capped at `rate_limits.max_entries` keys, on the
/// adapters' clock.
///
/// Fails if the decoy hash cannot be generated: without it, sign-in would
/// reveal which usernames exist (D6), so the server does not start.
pub async fn api(
    adapters: BizmouneAdapters,
    faults: Arc<dyn FaultReporter>,
    rate_limits: RateLimitConfig,
) -> Result<BizmouneApi, Fault> {
    let BizmouneAdapters {
        accounts,
        password_hasher,
        ids,
        verification_codes,
        code_hasher,
        code_delivery,
        access_tokens,
        clock,
    } = adapters;

    // Register and resend issue codes the same way (D24, D25).
    let code_issuance = Arc::new(IssueVerificationCodeWorkflow::new(
        verification_codes,
        code_hasher.clone(),
        clock.clone(),
    ));

    // Hashed once, with the same adapter and parameters as real
    // passwords, so verifying against it costs the same (D6).
    let decoy_hash = password_hasher.hash(&random_decoy_password()).await?;

    Ok(BizmouneApi {
        register_account: Arc::new(RegisterAccountHandler::new(
            accounts.clone(),
            password_hasher.clone(),
            ids,
            code_issuance.clone(),
            code_delivery.clone(),
            faults.clone(),
        )),
        authenticate_account: Arc::new(AuthenticateAccountHandler::new(
            accounts.clone(),
            password_hasher,
            access_tokens.clone(),
            decoy_hash,
        )),
        verify_account: Arc::new(VerifyAccountHandler::new(
            accounts.clone(),
            code_hasher,
            clock.clone(),
        )),
        resend_verification_code: Arc::new(ResendVerificationCodeHandler::new(
            accounts.clone(),
            code_issuance,
            code_delivery,
        )),
        identify_account: Arc::new(IdentifyAccountHandler::new(accounts)),
        verify_access_token: Arc::new(VerifyAccessTokenHandler::new(access_tokens.clone())),
        list_verification_keys: Arc::new(ListVerificationKeysHandler::new(access_tokens)),
        faults,
        rate_limiting: RateLimiting {
            rate_limiter: Arc::new(InMemoryRateLimiterAdapter::new(
                clock,
                rate_limits.max_entries,
            )),
            client_ip: rate_limits.client_ip,
        },
        rate_limits: rate_limits.bizmoune,
    })
}

fn random_decoy_password() -> String {
    format!("{:016x}", RandomState::new().build_hasher().finish())
}
