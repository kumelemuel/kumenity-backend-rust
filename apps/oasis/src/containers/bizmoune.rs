use crate::config::{
    access_token::AccessTokenConfig, outbox_key::OutboxKey, outbox_retention::OutboxRetention,
    rate_limit::RateLimitConfig, store::Store, verification_code::VerificationCodeKey,
};
use bizmoune_api::{BizmouneApi, rate_limits::RateLimiting};
use bizmoune_application::{
    commands::{
        authenticate_account::AuthenticateAccountHandler, register_account::RegisterAccountHandler,
        resend_verification_code::ResendVerificationCodeHandler,
        verify_account::VerifyAccountHandler,
    },
    ports::{
        inbound::account_event_subscriber::AccountEventSubscriber,
        outbound::{
            access_token_service::AccessTokenService,
            account_outbox_repository::AccountOutboxRepository,
            account_repository::AccountRepository,
            password_hashing_service::PasswordHashingService,
            verification_code_delivery_gateway::VerificationCodeDeliveryGateway,
            verification_code_hashing_service::VerificationCodeHashingService,
            verification_code_sealing_service::VerificationCodeSealingService,
            verification_code_service::VerificationCodeService,
        },
    },
    queries::{
        identify_account::IdentifyAccountHandler,
        list_verification_keys::ListVerificationKeysHandler,
        verify_access_token::VerifyAccessTokenHandler,
    },
    subscribers::deliver_verification_code::DeliverVerificationCodeSubscriber,
    workflows::issue_verification_code::IssueVerificationCodeWorkflow,
};
use bizmoune_infrastructure::{
    events::outbox_account_event_dispatcher::OutboxAccountEventDispatcher,
    persistence::in_memory::in_memory_account::InMemoryAccountAdapter,
    security::{
        aes_gcm_verification_code_sealing::AesGcmVerificationCodeSealingAdapter,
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

/// The accounts of `bizmoune` and their outbox, on the same store (D48): an
/// account and its events are saved together or not at all.
pub struct AccountStore {
    pub accounts: Arc<dyn AccountRepository>,
    pub outbox: Arc<dyn AccountOutboxRepository>,
}

impl AccountStore {
    /// In memory, as with `IDENTITY_STORE=memory`.
    pub fn in_memory() -> Self {
        let accounts = InMemoryAccountAdapter::new();
        let outbox = Arc::new(accounts.outbox());
        Self {
            accounts: Arc::new(accounts),
            outbox,
        }
    }
}

/// The outbound adapters of `bizmoune`. The composition root builds them
/// (`production`, with the accounts and outbox of `IDENTITY_STORE`, the SMTP
/// delivery of `SMTP_*`, the HMAC key of `VERIFICATION_CODE_KEY`, the
/// sealing key of `IDENTITY_OUTBOX_KEY` and the signing keys of
/// `OASIS_SIGNING_KEYS_DIR`); a test can hand in doubles instead, such as a
/// clock it moves.
pub struct BizmouneAdapters {
    pub accounts: Arc<dyn AccountRepository>,
    /// The outbox of `accounts`, on the same store (D48).
    pub outbox: Arc<dyn AccountOutboxRepository>,
    pub password_hasher: Arc<dyn PasswordHashingService>,
    pub ids: Arc<dyn IdGenerator>,
    pub verification_codes: Arc<dyn VerificationCodeService>,
    pub code_hasher: Arc<dyn VerificationCodeHashingService>,
    /// Seals the code for the outbox, and opens it to deliver it (D48).
    pub code_sealing: Arc<dyn VerificationCodeSealingService>,
    pub code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    pub access_tokens: Arc<dyn AccessTokenService>,
    /// When a code was issued and whether it expired (D24), the windows of
    /// the rate limits (D31) and the turns of the outbox (D48).
    pub clock: Arc<dyn Clock>,
}

impl BizmouneAdapters {
    /// The production adapters around `store` and `code_delivery`, which
    /// the caller picks (`accounts(&store)`, `code_delivery(&smtp)`): no
    /// store nor mail server is chosen here by default.
    pub fn production(
        access_tokens: &AccessTokenConfig,
        code_key: &VerificationCodeKey,
        outbox_key: &OutboxKey,
        store: AccountStore,
        code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    ) -> Self {
        // `VerificationCodeKey` and `OutboxKey` only admit the 32 bytes the
        // adapters ask.
        let code_hasher = HmacVerificationCodeHashingAdapter::new(code_key.as_bytes())
            .expect("invariante: VerificationCodeKey tiene 32 bytes o más");
        let code_sealing = AesGcmVerificationCodeSealingAdapter::new(outbox_key.as_bytes())
            .expect("invariante: OutboxKey tiene 32 bytes o más");
        Self {
            accounts: store.accounts,
            outbox: store.outbox,
            code_delivery,
            code_sealing: Arc::new(code_sealing),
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

/// The accounts of `bizmoune` and their outbox for `store`
/// (`IDENTITY_STORE`). A `Fault` here is a startup failure: `main` reports
/// it.
pub async fn accounts(store: &Store) -> Result<AccountStore, Fault> {
    Ok(match store {
        Store::Memory => AccountStore::in_memory(),
        Store::Postgres { url } => {
            let accounts = PostgresAccountAdapter::connect(url).await?;
            let outbox = Arc::new(accounts.outbox());
            AccountStore {
                accounts: Arc::new(accounts),
                outbox,
            }
        }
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
            FixedVerificationCodeSealingAdapter, SpyVerificationCodeDeliveryAdapter,
            SpyVerificationCodeHashingAdapter,
        };

        let accounts = FakeAccountAdapter::empty();
        Self {
            outbox: Arc::new(accounts.outbox_adapter()),
            accounts: Arc::new(accounts),
            code_sealing: Arc::new(FixedVerificationCodeSealingAdapter::new()),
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

/// What `bizmoune` runs: its api, for the router, and the dispatcher of its
/// outbox, which runs next to the server (D48).
pub struct Bizmoune {
    pub api: BizmouneApi,
    pub events: Arc<OutboxAccountEventDispatcher>,
}

/// Wires the use cases of `bizmoune` on `adapters` and hands them to its api,
/// with the rate limits of `rate_limits` (D31) on counters in memory, one
/// set per instance, capped at `rate_limits.max_entries` keys, on the
/// adapters' clock; and the dispatcher of its outbox, with its subscribers,
/// purging what was processed more than `outbox_retention` ago (D48).
///
/// Fails if the decoy hash cannot be generated: without it, sign-in would
/// reveal which usernames exist (D6), so the server does not start.
pub async fn wire(
    adapters: BizmouneAdapters,
    faults: Arc<dyn FaultReporter>,
    rate_limits: RateLimitConfig,
    outbox_retention: OutboxRetention,
) -> Result<Bizmoune, Fault> {
    let BizmouneAdapters {
        accounts,
        outbox,
        password_hasher,
        ids,
        verification_codes,
        code_hasher,
        code_sealing,
        code_delivery,
        access_tokens,
        clock,
    } = adapters;

    // Register and resend issue codes the same way (D24, D25, D48).
    let code_issuance = Arc::new(IssueVerificationCodeWorkflow::new(
        verification_codes,
        code_hasher.clone(),
        code_sealing.clone(),
        clock.clone(),
    ));

    let events = Arc::new(OutboxAccountEventDispatcher::new(
        outbox,
        subscribers(code_sealing, code_delivery, clock.clone()),
        clock.clone(),
        faults.clone(),
        outbox_retention.duration(),
    ));

    // Hashed once, with the same adapter and parameters as real
    // passwords, so verifying against it costs the same (D6).
    let decoy_hash = password_hasher.hash(&random_decoy_password()).await?;

    let api = BizmouneApi {
        register_account: Arc::new(RegisterAccountHandler::new(
            accounts.clone(),
            password_hasher.clone(),
            ids,
            code_issuance.clone(),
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
    };
    Ok(Bizmoune { api, events })
}

/// The reactions to the events of `Account`, in order (D48): today, the
/// delivery of the verification code (D23).
fn subscribers(
    code_sealing: Arc<dyn VerificationCodeSealingService>,
    code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    clock: Arc<dyn Clock>,
) -> Vec<Arc<dyn AccountEventSubscriber>> {
    vec![Arc::new(DeliverVerificationCodeSubscriber::new(
        code_sealing,
        code_delivery,
        clock,
    ))]
}

fn random_decoy_password() -> String {
    format!("{:016x}", RandomState::new().build_hasher().finish())
}
