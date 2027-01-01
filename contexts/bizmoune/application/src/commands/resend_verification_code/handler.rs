use super::{
    super::super::{
        errors::{already_verified::AlreadyVerified, not_found::NotFound},
        ports::{
            inbound::resend_verification_code_use_case::ResendVerificationCodeUseCase,
            outbound::{
                account_repository::AccountRepository, dtos::account_payloads::AccountSave,
                verification_code_delivery_gateway::VerificationCodeDeliveryGateway,
            },
        },
        workflows::issue_verification_code::IssueVerificationCodeWorkflow,
    },
    ResendVerificationCodeCommand, ResendVerificationCodeError, ResendVerificationCodeResource,
    ResendVerificationCodeResponse,
};
use bizmoune_domain::{
    errors::{AccountCodeRenewalError, EmailError},
    model::account::email::Email,
};
use kernel::{BoxFuture, Failure, Fault};
use std::sync::Arc;

/// Attempts at loading, renewing and saving before giving up (D26), as in
/// `VerifyAccountHandler`.
const SAVE_ATTEMPTS: usize = 3;

/// Orchestrates (HEX-7): loads the account, issues a new code with
/// `IssueVerificationCodeWorkflow`, asks the aggregate to renew its code
/// with the new digest (D24: a new expiry, and every attempt again, D25),
/// saves it and delivers the code. If
/// another save won in between, starts over from the load (D26).
///
/// The rate limits (D31) are not here: the HTTP adapter applies them before
/// calling the use case.
pub struct ResendVerificationCodeHandler {
    account_repository: Arc<dyn AccountRepository>,
    code_issuance: Arc<IssueVerificationCodeWorkflow>,
    code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
}

impl ResendVerificationCodeHandler {
    pub fn new(
        account_repository: Arc<dyn AccountRepository>,
        code_issuance: Arc<IssueVerificationCodeWorkflow>,
        code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    ) -> Self {
        Self {
            account_repository,
            code_issuance,
            code_delivery,
        }
    }
}

impl ResendVerificationCodeUseCase for ResendVerificationCodeHandler {
    fn execute(
        &self,
        cmd: ResendVerificationCodeCommand,
    ) -> BoxFuture<'_, Result<ResendVerificationCodeResponse, Failure<ResendVerificationCodeError>>>
    {
        Box::pin(async move {
            // Looked up normalized, as the registration stores it (D10). A
            // malformed email cannot belong to any account: `NotFound`, like an
            // unknown one, never a 400 (as in verify).
            let email = match Email::new(cmd.email) {
                Ok(email) => email,
                Err(EmailError::Invalid) => {
                    return Err(Failure::expected(NotFound {
                        resource: ResendVerificationCodeResource::Account,
                    }));
                }
            };

            // D26: another save may win between the load and ours (`Stale`).
            // Each attempt reloads the account and renews it again, never the
            // stale copy; after `SAVE_ATTEMPTS`, it is a `Fault`.
            for _ in 0..SAVE_ATTEMPTS {
                // `find_*` answers an Option; this use case requires the
                // account (ERR-1).
                let Some(account) = self.account_repository.find_by_email(email.value()).await?
                else {
                    return Err(Failure::expected(NotFound {
                        resource: ResendVerificationCodeResource::Account,
                    }));
                };

                let issued = self.code_issuance.run(account.id()).await?;

                // Domain error → flat leaf of the contract, by variant (ERR-2).
                let account = account
                    .renew_code(issued.digest, issued.issued_at)
                    .map_err(|error| match error {
                        AccountCodeRenewalError::AlreadyVerified => {
                            Failure::expected(AlreadyVerified)
                        }
                    })?;

                match self.account_repository.save(&account).await? {
                    // D23: only a saved code is delivered. Delivering is the
                    // purpose of this use case, so a failure is its `Fault`
                    // (a 500: the client retries), unlike the registration
                    // (D32). The `Fault` never carries the code (port
                    // contract).
                    AccountSave::Saved => {
                        self.code_delivery
                            .deliver(account.email(), &issued.code)
                            .await?;
                        return Ok(ResendVerificationCodeResponse);
                    }
                    AccountSave::Stale => continue,
                }
            }

            Err(Failure::Unexpected(Fault::new(
                "resend_verification_code: otro save ganó en cada intento",
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::super::testing::{
            AccountOperation, FakeAccountAdapter, FakeClockAdapter, FixedVerificationCodeAdapter,
            SpyVerificationCodeDeliveryAdapter, SpyVerificationCodeHashingAdapter, block_on,
        },
        *,
    };
    use bizmoune_domain::model::account::{
        account_factory::AccountFactory,
        account_status::AccountStatus,
        confirmation::Confirmation,
        pending_code::{CODE_LIFETIME, MAX_FAILED_ATTEMPTS},
    };
    use std::time::{Duration, SystemTime};

    type Outcome = Result<ResendVerificationCodeResponse, Failure<ResendVerificationCodeError>>;

    /// `dummy_account` (john@example.com) is pending with 123123; the
    /// resend draws 654321.
    const NEW_CODE: u32 = 654_321;

    /// The clock's `now` during each resend: long after the code of
    /// `dummy_account` was issued, so that one has expired.
    fn now() -> SystemTime {
        AccountFactory::issued_at() + CODE_LIFETIME + Duration::from_secs(3_600)
    }

    /// What the store keeps after resending: the digest of `NEW_CODE`,
    /// issued `now()`, with every attempt.
    fn renewed() -> AccountStatus {
        AccountFactory::pending_with(NEW_CODE, now(), 0)
    }

    fn with(email: &str) -> ResendVerificationCodeCommand {
        ResendVerificationCodeCommand {
            email: email.to_string(),
        }
    }

    fn pending() -> Arc<FakeAccountAdapter> {
        Arc::new(FakeAccountAdapter::containing([
            AccountFactory::dummy_account(),
        ]))
    }

    fn resend_with(
        repo: Arc<FakeAccountAdapter>,
        delivery: Arc<SpyVerificationCodeDeliveryAdapter>,
        command: ResendVerificationCodeCommand,
    ) -> Outcome {
        resend_drawing(
            repo,
            Arc::new(FixedVerificationCodeAdapter::new(NEW_CODE)),
            delivery,
            command,
        )
    }

    fn resend_drawing(
        repo: Arc<FakeAccountAdapter>,
        codes: Arc<FixedVerificationCodeAdapter>,
        delivery: Arc<SpyVerificationCodeDeliveryAdapter>,
        command: ResendVerificationCodeCommand,
    ) -> Outcome {
        let issuance = Arc::new(IssueVerificationCodeWorkflow::new(
            codes,
            Arc::new(SpyVerificationCodeHashingAdapter::new()),
            Arc::new(FakeClockAdapter::at(now())),
        ));
        block_on(ResendVerificationCodeHandler::new(repo, issuance, delivery).execute(command))
    }

    fn resend(repo: Arc<FakeAccountAdapter>, command: ResendVerificationCodeCommand) -> Outcome {
        resend_with(
            repo,
            Arc::new(SpyVerificationCodeDeliveryAdapter::new()),
            command,
        )
    }

    fn stored_status(repo: &FakeAccountAdapter) -> AccountStatus {
        *block_on(repo.find_by_email("john@example.com"))
            .expect("invariante: el Fake responde")
            .expect("invariante: la cuenta está guardada")
            .status()
    }

    fn assert_not_found(result: &Outcome) {
        assert!(
            matches!(
                result,
                Err(Failure::Expected(ResendVerificationCodeError::NotFound(
                    NotFound {
                        resource: ResendVerificationCodeResource::Account
                    }
                )))
            ),
            "{result:?}"
        );
    }

    /// D23: the new code replaces the pending one in the store and goes to
    /// the account's email.
    #[test]
    fn saves_the_new_code_and_delivers_it() {
        let repo = pending();
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = resend_with(repo.clone(), delivery.clone(), with("john@example.com"));

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(stored_status(&repo), renewed());
        assert_eq!(
            delivery.deliveries(),
            vec![("john@example.com".to_string(), NEW_CODE)]
        );
    }

    /// D24: the digest of the new code is bound to the account it goes to.
    #[test]
    fn hashes_the_new_code_for_the_found_account() {
        let hasher = Arc::new(SpyVerificationCodeHashingAdapter::new());
        let issuance = Arc::new(IssueVerificationCodeWorkflow::new(
            Arc::new(FixedVerificationCodeAdapter::new(NEW_CODE)),
            hasher.clone(),
            Arc::new(FakeClockAdapter::at(now())),
        ));

        block_on(
            ResendVerificationCodeHandler::new(
                pending(),
                issuance,
                Arc::new(SpyVerificationCodeDeliveryAdapter::new()),
            )
            .execute(with("john@example.com")),
        )
        .expect("resend");

        assert_eq!(
            hasher.hashed_for(),
            vec![AccountFactory::dummy_account().id().clone()]
        );
    }

    /// D24, D25: the new code brings its five attempts and its 30 minutes,
    /// even if the previous one ran out of both.
    #[test]
    fn resets_the_failed_attempts_and_the_expiry() {
        let spent = AccountFactory::dummy_account().with_status(AccountFactory::pending_with(
            123_123,
            AccountFactory::issued_at(),
            MAX_FAILED_ATTEMPTS,
        ));
        let repo = Arc::new(FakeAccountAdapter::containing([spent]));

        resend(repo.clone(), with("john@example.com")).expect("resend");

        assert_eq!(stored_status(&repo), renewed());
        let saved = block_on(repo.find_by_email("john@example.com"))
            .expect("invariante: el Fake responde")
            .expect("invariante: la cuenta está guardada");
        assert!(matches!(
            saved.confirm(&AccountFactory::digest_of(NEW_CODE), now() + CODE_LIFETIME),
            Ok(Confirmation::Confirmed(_))
        ));
    }

    /// D23: once resent, the previous code no longer verifies.
    #[test]
    fn the_previous_code_no_longer_confirms_the_saved_account() {
        let repo = pending();

        resend(repo.clone(), with("john@example.com")).expect("resend");

        let saved = block_on(repo.find_by_email("john@example.com"))
            .expect("invariante: el Fake responde")
            .expect("invariante: la cuenta está guardada");
        assert!(matches!(
            saved.confirm(&AccountFactory::digest_of(123_123), now()),
            Ok(Confirmation::WrongCode(_))
        ));
    }

    /// The email is looked up normalized, as the registration stores it.
    #[test]
    fn resends_with_an_email_that_differs_only_in_case_or_surrounding_spaces() {
        for email in ["John@Example.COM", "  john@example.com  "] {
            let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

            let result = resend_with(pending(), delivery.clone(), with(email));

            assert!(result.is_ok(), "{email:?}: {result:?}");
            assert_eq!(
                delivery.deliveries(),
                vec![("john@example.com".to_string(), NEW_CODE)],
                "{email:?}"
            );
        }
    }

    /// D27: an unknown account is `NotFound`, as in verify.
    #[test]
    fn fails_with_not_found_when_email_is_unknown() {
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = resend_with(
            Arc::new(FakeAccountAdapter::empty()),
            delivery.clone(),
            with("not-exists@example.com"),
        );

        assert_not_found(&result);
        assert!(delivery.deliveries().is_empty());
    }

    /// A malformed email cannot belong to any account: `NotFound`, as in
    /// verify, never a 400.
    #[test]
    fn fails_with_not_found_when_email_is_malformed() {
        let result = resend(pending(), with("not an email"));

        assert_not_found(&result);
    }

    /// D21: an active account has no code to resend.
    #[test]
    fn fails_with_already_verified_when_account_is_already_verified() {
        let verified = AccountFactory::dummy_account().with_status(AccountStatus::Active);
        let repo = Arc::new(FakeAccountAdapter::containing([verified]));
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = resend_with(repo.clone(), delivery.clone(), with("john@example.com"));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(
                    ResendVerificationCodeError::AlreadyVerified(AlreadyVerified)
                ))
            ),
            "{result:?}"
        );
        assert_eq!(stored_status(&repo), AccountStatus::Active);
        assert!(delivery.deliveries().is_empty());
    }

    /// D26: another save won twice; the third attempt saves and delivers
    /// once.
    #[test]
    fn resends_after_two_stale_saves() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([AccountFactory::dummy_account()]).stale_saves(2),
        );
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = resend_with(repo.clone(), delivery.clone(), with("john@example.com"));

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(stored_status(&repo), renewed());
        assert_eq!(delivery.deliveries().len(), 1);
    }

    /// D26: three attempts at most; still colliding is a `Fault`, and no
    /// code that was not saved is delivered.
    #[test]
    fn fails_with_unexpected_after_three_stale_saves() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([AccountFactory::dummy_account()]).stale_saves(3),
        );
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = resend_with(repo.clone(), delivery.clone(), with("john@example.com"));

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
        assert_eq!(stored_status(&repo), AccountFactory::pending(123_123));
        assert!(delivery.deliveries().is_empty());
    }

    /// D26: the retry reloads the account and renews it again. Another save
    /// verified it first, so the retry finds it already verified; the stale
    /// copy would have put a pending code back on a verified account.
    #[test]
    fn retries_on_the_reloaded_account_not_on_the_stale_copy() {
        let pending = AccountFactory::dummy_account();
        let verified_by_another = pending.clone().with_status(AccountStatus::Active);
        let repo = Arc::new(
            FakeAccountAdapter::containing([pending]).overtaken_on_save_by(verified_by_another),
        );
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = resend_with(repo.clone(), delivery.clone(), with("john@example.com"));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(
                    ResendVerificationCodeError::AlreadyVerified(AlreadyVerified)
                ))
            ),
            "{result:?}"
        );
        assert_eq!(stored_status(&repo), AccountStatus::Active);
        assert!(delivery.deliveries().is_empty());
    }

    /// Unlike the registration (D32), delivering is the purpose of resend:
    /// a failed delivery is a `Fault` (a 500), so the client retries. The
    /// new code is already saved.
    #[test]
    fn fails_with_unexpected_when_deliver_fails() {
        let repo = pending();
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::failing());

        let result = resend_with(repo.clone(), delivery.clone(), with("john@example.com"));

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
        assert_eq!(delivery.deliveries().len(), 1);
        assert_eq!(stored_status(&repo), renewed());
    }

    #[test]
    fn fails_with_unexpected_when_find_by_email_fails() {
        let result = resend(
            Arc::new(FakeAccountAdapter::failing()),
            with("john@example.com"),
        );

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    #[test]
    fn fails_with_unexpected_when_generate_fails() {
        let repo = pending();
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = resend_drawing(
            repo.clone(),
            Arc::new(FixedVerificationCodeAdapter::failing()),
            delivery.clone(),
            with("john@example.com"),
        );

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
        assert_eq!(stored_status(&repo), AccountFactory::pending(123_123));
        assert!(delivery.deliveries().is_empty());
    }

    #[test]
    fn fails_with_unexpected_when_save_fails() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([AccountFactory::dummy_account()])
                .failing_on(AccountOperation::Save),
        );
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());

        let result = resend_with(repo, delivery.clone(), with("john@example.com"));

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
        assert!(delivery.deliveries().is_empty());
    }
}
