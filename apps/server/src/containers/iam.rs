use crate::config::{jwt::JwtConfig, rate_limit::RateLimitConfig, store::Store};
use edge_http::InMemoryRateLimiterAdapter;
use iam_api::IamApi;
use iam_application::{
    commands::{
        authenticate_account::AuthenticateAccountHandler, register_account::RegisterAccountHandler,
        resend_verification_code::ResendVerificationCodeHandler,
        verify_account::VerifyAccountHandler,
    },
    ports::outbound::{
        access_token_service::AccessTokenService, account_repository::AccountRepository,
        password_hashing_service::PasswordHashingService,
        verification_code_delivery_gateway::VerificationCodeDeliveryGateway,
        verification_code_service::VerificationCodeService,
    },
    queries::{
        identify_account::IdentifyAccountHandler, verify_access_token::VerifyAccessTokenHandler,
    },
};
use iam_infrastructure::{
    persistence::in_memory::in_memory_account::InMemoryAccountAdapter,
    security::{
        argon2_password_hashing::Argon2PasswordHashingAdapter,
        rand_verification_code::RandVerificationCodeAdapter,
    },
    services::jwt_access_token::JwtAccessTokenAdapter,
};
use iam_infrastructure_postgres::PostgresAccountAdapter;
use iam_infrastructure_smtp::{SmtpSettings, SmtpVerificationCodeDeliveryAdapter};
use infrastructure_system::SystemClockAdapter;
use infrastructure_uuid::UuidIdGeneratorAdapter;
use kernel::{Fault, FaultReporter, IdGenerator};
use std::{
    hash::{BuildHasher, Hasher, RandomState},
    sync::Arc,
};

/// The outbound adapters of `iam`. The composition root builds them
/// (`production`, with the account repository of `IAM_STORE` and the SMTP
/// delivery of `SMTP_*`); a test can hand in doubles instead.
pub struct IamAdapters {
    pub accounts: Arc<dyn AccountRepository>,
    pub password_hasher: Arc<dyn PasswordHashingService>,
    pub ids: Arc<dyn IdGenerator>,
    pub verification_codes: Arc<dyn VerificationCodeService>,
    pub code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    pub access_tokens: Arc<dyn AccessTokenService>,
}

impl IamAdapters {
    /// The production adapters around `accounts` and `code_delivery`, which
    /// the caller picks (`accounts(&store)`, `code_delivery(&smtp)`): no
    /// store nor mail server is chosen here by default.
    pub fn production(
        jwt: &JwtConfig,
        accounts: Arc<dyn AccountRepository>,
        code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    ) -> Self {
        Self {
            accounts,
            code_delivery,
            password_hasher: Arc::new(Argon2PasswordHashingAdapter::new()),
            ids: Arc::new(UuidIdGeneratorAdapter),
            verification_codes: Arc::new(RandVerificationCodeAdapter),
            access_tokens: Arc::new(JwtAccessTokenAdapter::new(
                jwt.secret.clone(),
                jwt.expiration_time,
            )),
        }
    }
}

/// The account repository of `iam` for `store` (`IAM_STORE`). A `Fault` here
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
impl IamAdapters {
    /// Doubles of `iam_application::testing`: healthy, without real I/O.
    pub(crate) fn doubles() -> Self {
        use iam_application::testing::{
            FakeAccessTokenAdapter, FakeAccountAdapter, FixedIdGeneratorAdapter,
            FixedPasswordHashingAdapter, FixedVerificationCodeAdapter,
            SpyVerificationCodeDeliveryAdapter,
        };

        Self {
            accounts: Arc::new(FakeAccountAdapter::empty()),
            password_hasher: Arc::new(FixedPasswordHashingAdapter::new()),
            ids: Arc::new(FixedIdGeneratorAdapter(
                "6f1c1a9e-3a3e-4d7b-9d0c-2f5b0f6a7c11",
            )),
            verification_codes: Arc::new(FixedVerificationCodeAdapter::new(123_456)),
            code_delivery: Arc::new(SpyVerificationCodeDeliveryAdapter::new()),
            access_tokens: Arc::new(FakeAccessTokenAdapter::new()),
        }
    }
}

/// Wires the use cases of `iam` on `adapters` and hands them to its api,
/// with the rate limits of `rate_limits` (D31) on counters in memory, one
/// set per instance, capped at `rate_limits.max_entries` keys.
///
/// Fails if the decoy hash cannot be generated: without it, sign-in would
/// reveal which usernames exist (D6), so the server does not start.
pub async fn api(
    adapters: IamAdapters,
    faults: Arc<dyn FaultReporter>,
    rate_limits: RateLimitConfig,
) -> Result<IamApi, Fault> {
    let IamAdapters {
        accounts,
        password_hasher,
        ids,
        verification_codes,
        code_delivery,
        access_tokens,
    } = adapters;

    // Hashed once, with the same adapter and parameters as real
    // passwords, so verifying against it costs the same (D6).
    let decoy_hash = password_hasher.hash(&random_decoy_password()).await?;

    Ok(IamApi {
        register_account: Arc::new(RegisterAccountHandler::new(
            accounts.clone(),
            password_hasher.clone(),
            ids,
            verification_codes.clone(),
            code_delivery.clone(),
            faults.clone(),
        )),
        authenticate_account: Arc::new(AuthenticateAccountHandler::new(
            accounts.clone(),
            password_hasher,
            access_tokens.clone(),
            decoy_hash,
        )),
        verify_account: Arc::new(VerifyAccountHandler::new(accounts.clone())),
        resend_verification_code: Arc::new(ResendVerificationCodeHandler::new(
            accounts.clone(),
            verification_codes,
            code_delivery,
        )),
        identify_account: Arc::new(IdentifyAccountHandler::new(accounts)),
        verify_access_token: Arc::new(VerifyAccessTokenHandler::new(access_tokens)),
        faults,
        rate_limiter: Arc::new(InMemoryRateLimiterAdapter::new(
            Arc::new(SystemClockAdapter),
            rate_limits.max_entries,
        )),
        resend_limits: rate_limits.resend,
        client_ip: rate_limits.client_ip,
    })
}

fn random_decoy_password() -> String {
    format!("{:016x}", RandomState::new().build_hasher().finish())
}
