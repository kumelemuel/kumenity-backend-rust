use super::{
    super::super::{
        errors::{
            already_verified::AlreadyVerified, code_expired::CodeExpired, not_found::NotFound,
            validation::Validation, wrong_verification_code::WrongVerificationCode,
        },
        ports::{
            inbound::verify_account_use_case::VerifyAccountUseCase,
            outbound::{
                account_repository::AccountRepository, dtos::account_payloads::AccountSave,
                verification_code_hashing_service::VerificationCodeHashingService,
            },
        },
    },
    VerifyAccountCommand, VerifyAccountError, VerifyAccountField, VerifyAccountResource,
    VerifyAccountResponse,
};
use bizmoune_domain::{
    errors::{AccountConfirmationError, CodeValidationError, EmailError},
    model::account::{code_validation::CodeValidation, confirmation::Confirmation, email::Email},
};
use kernel::{BoxFuture, Clock, Failure, Fault};
use std::sync::Arc;

/// Attempts at loading, confirming and saving before giving up (D26).
const SAVE_ATTEMPTS: usize = 3;

/// Orchestrates (HEX-7): loads the account, hashes the submitted code, asks
/// the aggregate to confirm the registration at the clock's `now` and saves
/// what it decided, then answers. If another save won in between, starts
/// over from the load (D26).
///
/// A wrong code is saved too, before answering: the failed attempt is part
/// of the account (D25), and a lost one would give a sixth try.
///
/// Deviation from ERR-2, accepted: ERR-2 keeps the leaves for aborts that
/// leave no state, and here `WrongVerificationCode` and `CodeExpired` come
/// after a save. The failed attempt is the change of state D25 asks for, not
/// a side effect, and D21/D29 fix the 400: moving it to
/// `VerifyAccountResponse` would make `api` turn a success into a 400.
/// Recorded in «Aceptado» of `docs/harness-adoption.md`.
///
/// The order is today's: the account first, then the code. An unknown or
/// malformed email is `NotFound` even with a code out of range.
pub struct VerifyAccountHandler {
    account_repository: Arc<dyn AccountRepository>,
    code_hasher: Arc<dyn VerificationCodeHashingService>,
    clock: Arc<dyn Clock>,
}

impl VerifyAccountHandler {
    pub fn new(
        account_repository: Arc<dyn AccountRepository>,
        code_hasher: Arc<dyn VerificationCodeHashingService>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            account_repository,
            code_hasher,
            clock,
        }
    }
}

impl VerifyAccountUseCase for VerifyAccountHandler {
    fn execute(
        &self,
        cmd: VerifyAccountCommand,
    ) -> BoxFuture<'_, Result<VerifyAccountResponse, Failure<VerifyAccountError>>> {
        Box::pin(async move {
            // Looked up normalized, as the registration stores it (D10). A
            // malformed email cannot belong to any account: `NotFound`, like an
            // unknown one, never a new 400.
            let email = match Email::new(cmd.email) {
                Ok(email) => email,
                Err(EmailError::Invalid) => {
                    return Err(Failure::expected(NotFound {
                        resource: VerifyAccountResource::Account,
                    }));
                }
            };

            // D26: another save may win between the load and ours (`Stale`).
            // Each attempt reloads the account and confirms it again, never
            // the stale copy; after `SAVE_ATTEMPTS`, it is a `Fault`.
            for _ in 0..SAVE_ATTEMPTS {
                // `find_*` answers an Option; this use case requires the
                // account (ERR-1). `?` propagates the `Fault` as tree B.
                let Some(account) = self.account_repository.find_by_email(email.value()).await?
                else {
                    return Err(Failure::expected(NotFound {
                        resource: VerifyAccountResource::Account,
                    }));
                };

                // Domain errors → flat leaf of the contract, by variant (ERR-2).
                let code = CodeValidation::new(cmd.code).map_err(|error| match error {
                    CodeValidationError::Invalid => Failure::expected(Validation {
                        field: VerifyAccountField::Code,
                    }),
                })?;
                // D24: the digest the account keeps is bound to it.
                let submitted = self.code_hasher.hash(account.id(), &code).await?;

                // Each refusal that changes nothing to its own leaf (D21, D29).
                let confirmation =
                    account
                        .confirm(&submitted, self.clock.now())
                        .map_err(|error| match error {
                            AccountConfirmationError::CodeExpired => Failure::expected(CodeExpired),
                            AccountConfirmationError::AlreadyVerified => {
                                Failure::expected(AlreadyVerified)
                            }
                        })?;

                // What the aggregate decided is saved before answering, also
                // a failed attempt (D25).
                let (account, answer) = match confirmation {
                    Confirmation::Confirmed(account) => (account, Ok(VerifyAccountResponse)),
                    Confirmation::WrongCode(account) => {
                        (account, Err(Failure::expected(WrongVerificationCode)))
                    }
                    // D29: the attempt that spends the code answers as an
                    // expired one.
                    Confirmation::Exhausted(account) => {
                        (account, Err(Failure::expected(CodeExpired)))
                    }
                };

                match self.account_repository.save(&account).await? {
                    AccountSave::Saved => return answer,
                    AccountSave::Stale => continue,
                }
            }

            Err(Failure::Unexpected(Fault::new(
                "verify_account: otro save ganó en cada intento",
            )))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::super::testing::{
            AccountOperation, FakeAccountAdapter, FakeClockAdapter,
            SpyVerificationCodeHashingAdapter, block_on,
        },
        *,
    };
    use bizmoune_domain::model::account::{
        Account,
        account_factory::AccountFactory,
        account_status::AccountStatus,
        confirmation::Confirmation,
        pending_code::{CODE_LIFETIME, MAX_FAILED_ATTEMPTS},
    };
    use std::time::Duration;

    type Outcome = Result<VerifyAccountResponse, Failure<VerifyAccountError>>;

    /// `dummy_account` is pending verification with the code 123123.
    const CODE: u32 = 123_123;
    const WRONG: u32 = 123_111;

    fn valid_command() -> VerifyAccountCommand {
        with("john@example.com", CODE)
    }

    fn with(email: &str, code: u32) -> VerifyAccountCommand {
        VerifyAccountCommand {
            email: email.to_string(),
            code,
        }
    }

    /// A minute after the code of `dummy_account` was issued.
    fn in_time() -> Arc<FakeClockAdapter> {
        clock_after(Duration::from_secs(60))
    }

    fn clock_after(elapsed: Duration) -> Arc<FakeClockAdapter> {
        Arc::new(FakeClockAdapter::at(AccountFactory::issued_at() + elapsed))
    }

    fn verify_with(repo: Arc<FakeAccountAdapter>, command: VerifyAccountCommand) -> Outcome {
        verify_at(repo, in_time(), command)
    }

    fn verify_at(
        repo: Arc<FakeAccountAdapter>,
        clock: Arc<FakeClockAdapter>,
        command: VerifyAccountCommand,
    ) -> Outcome {
        verify_hashing_with(
            repo,
            Arc::new(SpyVerificationCodeHashingAdapter::new()),
            clock,
            command,
        )
    }

    fn verify_hashing_with(
        repo: Arc<FakeAccountAdapter>,
        hasher: Arc<SpyVerificationCodeHashingAdapter>,
        clock: Arc<FakeClockAdapter>,
        command: VerifyAccountCommand,
    ) -> Outcome {
        block_on(VerifyAccountHandler::new(repo, hasher, clock).execute(command))
    }

    fn pending() -> Arc<FakeAccountAdapter> {
        Arc::new(FakeAccountAdapter::containing([
            AccountFactory::dummy_account(),
        ]))
    }

    /// `dummy_account` with `failed_attempts` already failed.
    fn pending_with(failed_attempts: u8) -> Arc<FakeAccountAdapter> {
        Arc::new(FakeAccountAdapter::containing([
            AccountFactory::dummy_account().with_status(AccountFactory::pending_with(
                CODE,
                AccountFactory::issued_at(),
                failed_attempts,
            )),
        ]))
    }

    fn stored(repo: &FakeAccountAdapter) -> Account {
        block_on(repo.find_by_email("john@example.com"))
            .expect("invariante: el Fake responde")
            .expect("invariante: la cuenta está guardada")
    }

    fn stored_failed_attempts(repo: &FakeAccountAdapter) -> u8 {
        match stored(repo).status() {
            AccountStatus::Registered { pending } => pending.failed_attempts(),
            AccountStatus::Active => panic!("invariante: la cuenta sigue pendiente"),
        }
    }

    /// D24: the submitted code is hashed for the account it is checked
    /// against: the digest it keeps was bound to it.
    #[test]
    fn hashes_the_submitted_code_for_the_found_account() {
        let hasher = Arc::new(SpyVerificationCodeHashingAdapter::new());

        let result = verify_hashing_with(pending(), hasher.clone(), in_time(), valid_command());

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(
            hasher.hashed_for(),
            vec![AccountFactory::dummy_account().id().clone()]
        );
    }

    fn assert_wrong_verification_code(result: &Outcome) {
        assert!(
            matches!(
                result,
                Err(Failure::Expected(
                    VerifyAccountError::WrongVerificationCode(WrongVerificationCode)
                ))
            ),
            "{result:?}"
        );
    }

    fn assert_code_expired(result: &Outcome) {
        assert!(
            matches!(
                result,
                Err(Failure::Expected(VerifyAccountError::CodeExpired(
                    CodeExpired
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn verify_account_successfully() {
        let repo = pending();

        let result = verify_with(repo.clone(), valid_command());

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(stored(&repo).status().as_str(), "active");
    }

    #[test]
    fn fails_with_not_found_when_email_is_unknown() {
        let result = verify_with(
            Arc::new(FakeAccountAdapter::empty()),
            with("not-exists@example.com", CODE),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(VerifyAccountError::NotFound(NotFound {
                    resource: VerifyAccountResource::Account
                })))
            ),
            "{result:?}"
        );
    }

    /// The email is looked up normalized, as the registration stores it.
    #[test]
    fn verifies_with_an_email_that_differs_only_in_case_or_surrounding_spaces() {
        for email in ["John@Example.COM", "  john@example.com  "] {
            let result = verify_with(pending(), with(email, CODE));

            assert!(result.is_ok(), "{email:?}: {result:?}");
        }
    }

    /// A malformed email is answered like an unknown one: no new 400.
    #[test]
    fn fails_with_not_found_when_email_is_malformed() {
        let result = verify_with(pending(), with("not an email", CODE));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(VerifyAccountError::NotFound(NotFound {
                    resource: VerifyAccountResource::Account
                })))
            ),
            "{result:?}"
        );
    }

    /// Account before code: today's order (see the handler).
    #[test]
    fn fails_with_not_found_before_checking_the_code() {
        let result = verify_with(
            Arc::new(FakeAccountAdapter::empty()),
            with("not-exists@example.com", 99_999),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(VerifyAccountError::NotFound(_)))
            ),
            "{result:?}"
        );
    }

    /// A code out of range is not an attempt: nothing is counted.
    #[test]
    fn fails_when_code_is_out_of_range() {
        for code in [0, 99_999, 1_000_000] {
            let repo = pending();

            let result = verify_with(repo.clone(), with("john@example.com", code));

            assert!(
                matches!(
                    result,
                    Err(Failure::Expected(VerifyAccountError::Validation(
                        Validation {
                            field: VerifyAccountField::Code
                        }
                    )))
                ),
                "{code}: {result:?}"
            );
            assert_eq!(stored_failed_attempts(&repo), 0, "{code}");
        }
    }

    /// D25: the failed attempt is saved before answering.
    #[test]
    fn a_wrong_code_is_wrong_verification_code_and_saves_the_attempt() {
        let repo = pending();

        let result = verify_with(repo.clone(), with("john@example.com", WRONG));

        assert_wrong_verification_code(&result);
        assert_eq!(stored_failed_attempts(&repo), 1);
    }

    /// D25, D29: attempts 1 to 4 are `WrongVerificationCode`; the fifth, the
    /// one that spends the code, is `CodeExpired`. Each one is saved.
    #[test]
    fn the_fifth_wrong_code_in_a_row_is_code_expired() {
        let repo = pending();

        for attempt in 1..MAX_FAILED_ATTEMPTS {
            let result = verify_with(repo.clone(), with("john@example.com", WRONG));

            assert_wrong_verification_code(&result);
            assert_eq!(stored_failed_attempts(&repo), attempt);
        }
        let fifth = verify_with(repo.clone(), with("john@example.com", WRONG));

        assert_code_expired(&fifth);
        assert_eq!(stored_failed_attempts(&repo), MAX_FAILED_ATTEMPTS);
    }

    /// D29: once spent, even the right code is `CodeExpired`, and the
    /// account stays pending.
    #[test]
    fn the_right_code_after_the_attempts_ran_out_is_code_expired() {
        let repo = pending_with(MAX_FAILED_ATTEMPTS);

        let result = verify_with(repo.clone(), valid_command());

        assert_code_expired(&result);
        assert_eq!(stored(&repo).status().as_str(), "registered");
    }

    /// D24: at exactly 30 minutes the code still confirms.
    #[test]
    fn the_right_code_at_exactly_thirty_minutes_verifies() {
        let result = verify_at(pending(), clock_after(CODE_LIFETIME), valid_command());

        assert!(result.is_ok(), "{result:?}");
    }

    /// D24, D29: past 30 minutes, the right code is `CodeExpired`; nothing
    /// is counted nor saved.
    #[test]
    fn the_right_code_past_thirty_minutes_is_code_expired() {
        let repo = pending();

        let result = verify_at(
            repo.clone(),
            clock_after(CODE_LIFETIME + Duration::from_secs(1)),
            valid_command(),
        );

        assert_code_expired(&result);
        assert_eq!(stored(&repo).version(), 0, "nothing is saved");
    }

    /// D21: verifying an account already verified is `AlreadyVerified`,
    /// not the `WrongVerificationCode` of a wrong code.
    #[test]
    fn fails_with_already_verified_when_account_is_already_verified() {
        let repo = pending();
        verify_with(repo.clone(), valid_command()).expect("first verification");

        for code in [CODE, WRONG] {
            let result = verify_with(repo.clone(), with("john@example.com", code));

            assert!(
                matches!(
                    result,
                    Err(Failure::Expected(VerifyAccountError::AlreadyVerified(
                        AlreadyVerified
                    )))
                ),
                "{code}: {result:?}"
            );
        }
    }

    /// D26: another save won twice; the third attempt saves.
    #[test]
    fn verifies_after_two_stale_saves() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([AccountFactory::dummy_account()]).stale_saves(2),
        );

        let result = verify_with(repo.clone(), valid_command());

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(stored(&repo).status().as_str(), "active");
    }

    /// D25, D26: a failed attempt whose save is `Stale` is counted again on
    /// the reloaded account and saved: it is not lost, nor counted twice.
    #[test]
    fn a_wrong_code_is_saved_after_a_stale_save() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([AccountFactory::dummy_account()]).stale_saves(1),
        );

        let result = verify_with(repo.clone(), with("john@example.com", WRONG));

        assert_wrong_verification_code(&result);
        assert_eq!(stored_failed_attempts(&repo), 1);
    }

    /// D25, D26: another failed attempt was saved in between; the retry
    /// counts on top of it, so this one is the fifth and spends the code.
    #[test]
    fn a_wrong_code_counts_on_top_of_the_attempt_that_overtook_it() {
        let pending = AccountFactory::dummy_account().with_status(AccountFactory::pending_with(
            CODE,
            AccountFactory::issued_at(),
            MAX_FAILED_ATTEMPTS - 2,
        ));
        let Ok(Confirmation::WrongCode(failed_by_another)) = pending.confirm(
            &AccountFactory::digest_of(WRONG),
            AccountFactory::issued_at(),
        ) else {
            panic!("invariante: otro código es WrongCode");
        };
        let repo = Arc::new(
            FakeAccountAdapter::containing([pending]).overtaken_on_save_by(failed_by_another),
        );

        let result = verify_with(repo.clone(), with("john@example.com", WRONG));

        assert_code_expired(&result);
        assert_eq!(stored_failed_attempts(&repo), MAX_FAILED_ATTEMPTS);
    }

    /// D26: three attempts at most; still colliding is a `Fault`.
    #[test]
    fn fails_with_unexpected_after_three_stale_saves() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([AccountFactory::dummy_account()]).stale_saves(3),
        );

        let result = verify_with(repo.clone(), valid_command());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
        assert_eq!(stored(&repo).status().as_str(), "registered");
    }

    /// D26: the retry reloads the account and confirms it again. Another
    /// save verified it first, so the retry finds it already verified; the
    /// stale copy would have been confirmed and saved over it.
    #[test]
    fn retries_on_the_reloaded_account_not_on_the_stale_copy() {
        let pending = AccountFactory::dummy_account();
        let verified_by_another = pending.clone().with_status(AccountStatus::Active);
        let repo = Arc::new(
            FakeAccountAdapter::containing([pending]).overtaken_on_save_by(verified_by_another),
        );

        let result = verify_with(repo, valid_command());

        assert!(
            matches!(
                result,
                Err(Failure::Expected(VerifyAccountError::AlreadyVerified(
                    AlreadyVerified
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_unexpected_when_find_by_email_fails() {
        let result = verify_with(Arc::new(FakeAccountAdapter::failing()), valid_command());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    /// Without the digest there is no attempt: nothing is counted.
    #[test]
    fn fails_with_unexpected_when_hashing_fails() {
        let repo = pending();

        let result = verify_hashing_with(
            repo.clone(),
            Arc::new(SpyVerificationCodeHashingAdapter::failing()),
            in_time(),
            with("john@example.com", WRONG),
        );

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
        assert_eq!(stored_failed_attempts(&repo), 0);
    }

    #[test]
    fn fails_with_unexpected_when_save_fails() {
        for code in [CODE, WRONG] {
            let repo = Arc::new(
                FakeAccountAdapter::containing([AccountFactory::dummy_account()])
                    .failing_on(AccountOperation::Save),
            );

            let result = verify_with(repo, with("john@example.com", code));

            assert!(
                matches!(result, Err(Failure::Unexpected(_))),
                "{code}: {result:?}"
            );
        }
    }
}
