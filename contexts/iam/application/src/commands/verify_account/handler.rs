use super::{
    super::super::{
        errors::{
            already_verified::AlreadyVerified, invalid_verification::InvalidVerification,
            not_found::NotFound, validation::Validation,
        },
        ports::{
            inbound::verify_account_use_case::VerifyAccountUseCase,
            outbound::{
                account_repository::AccountRepository, dtos::account_payloads::AccountSave,
            },
        },
    },
    VerifyAccountCommand, VerifyAccountError, VerifyAccountField, VerifyAccountResource,
    VerifyAccountResponse,
};
use iam_domain::{
    errors::{AccountConfirmationError, CodeValidationError, EmailError},
    model::account::{code_validation::CodeValidation, email::Email},
};
use kernel::{BoxFuture, Failure, Fault};
use std::sync::Arc;

/// Attempts at loading, confirming and saving before giving up (D26).
const SAVE_ATTEMPTS: usize = 3;

/// Orchestrates (HEX-7): loads the account, builds the code, asks the
/// aggregate to confirm the registration and saves it. If another save won
/// in between, starts over from the load (D26).
///
/// The order is today's: the account first, then the code. An unknown or
/// malformed email is `NotFound` even with a code out of range.
pub struct VerifyAccountHandler {
    account_repository: Arc<dyn AccountRepository>,
}

impl VerifyAccountHandler {
    pub fn new(account_repository: Arc<dyn AccountRepository>) -> Self {
        Self { account_repository }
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

                let account = account
                    .confirm(code)
                    // Each domain refusal to its own leaf (D21).
                    .map_err(|error| match error {
                        AccountConfirmationError::WrongCode => {
                            Failure::expected(InvalidVerification)
                        }
                        AccountConfirmationError::AlreadyVerified => {
                            Failure::expected(AlreadyVerified)
                        }
                    })?;

                match self.account_repository.save(&account).await? {
                    AccountSave::Saved => return Ok(VerifyAccountResponse),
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
        super::super::super::testing::{AccountOperation, FakeAccountAdapter, block_on},
        *,
    };
    use iam_domain::model::account::account_factory::AccountFactory;

    type Outcome = Result<VerifyAccountResponse, Failure<VerifyAccountError>>;

    /// `dummy_account` is pending verification with the code 123123.
    fn valid_command() -> VerifyAccountCommand {
        with("john@example.com", 123123)
    }

    fn with(email: &str, code: u32) -> VerifyAccountCommand {
        VerifyAccountCommand {
            email: email.to_string(),
            code,
        }
    }

    fn verify_with(repo: Arc<FakeAccountAdapter>, command: VerifyAccountCommand) -> Outcome {
        block_on(VerifyAccountHandler::new(repo).execute(command))
    }

    fn pending() -> Arc<FakeAccountAdapter> {
        Arc::new(FakeAccountAdapter::containing([
            AccountFactory::dummy_account(),
        ]))
    }

    #[test]
    fn verify_account_successfully() {
        let repo = pending();

        let result = verify_with(repo.clone(), valid_command());

        assert!(result.is_ok(), "{result:?}");
        let saved = block_on(repo.find_by_email("john@example.com"))
            .expect("invariante: el Fake responde")
            .expect("invariante: la cuenta está guardada");
        assert_eq!(saved.status().as_str(), "active");
    }

    #[test]
    fn fails_with_not_found_when_email_is_unknown() {
        let result = verify_with(
            Arc::new(FakeAccountAdapter::empty()),
            with("not-exists@example.com", 123123),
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
            let result = verify_with(pending(), with(email, 123123));

            assert!(result.is_ok(), "{email:?}: {result:?}");
        }
    }

    /// A malformed email is answered like an unknown one: no new 400.
    #[test]
    fn fails_with_not_found_when_email_is_malformed() {
        let result = verify_with(pending(), with("not an email", 123123));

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

    #[test]
    fn fails_when_code_is_out_of_range() {
        for code in [0, 99_999, 1_000_000] {
            let result = verify_with(pending(), with("john@example.com", code));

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
        }
    }

    #[test]
    fn fails_with_invalid_verification_when_code_does_not_match() {
        let result = verify_with(pending(), with("john@example.com", 123111));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(VerifyAccountError::InvalidVerification(
                    InvalidVerification
                )))
            ),
            "{result:?}"
        );
    }

    /// D21: verifying an account already verified is `AlreadyVerified`,
    /// not the `InvalidVerification` of a wrong code.
    #[test]
    fn fails_with_already_verified_when_account_is_already_verified() {
        let repo = pending();
        verify_with(repo.clone(), valid_command()).expect("first verification");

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

    fn stored_status(repo: &FakeAccountAdapter) -> &'static str {
        block_on(repo.find_by_email("john@example.com"))
            .expect("invariante: el Fake responde")
            .expect("invariante: la cuenta está guardada")
            .status()
            .as_str()
    }

    /// D26: another save won twice; the third attempt saves.
    #[test]
    fn verifies_after_two_stale_saves() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([AccountFactory::dummy_account()]).stale_saves(2),
        );

        let result = verify_with(repo.clone(), valid_command());

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(stored_status(&repo), "active");
    }

    /// D26: three attempts at most; still colliding is a `Fault`.
    #[test]
    fn fails_with_unexpected_after_three_stale_saves() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([AccountFactory::dummy_account()]).stale_saves(3),
        );

        let result = verify_with(repo.clone(), valid_command());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
        assert_eq!(stored_status(&repo), "registered");
    }

    /// D26: the retry reloads the account and confirms it again. Another
    /// save verified it first, so the retry finds it already verified; the
    /// stale copy would have been confirmed and saved over it.
    #[test]
    fn retries_on_the_reloaded_account_not_on_the_stale_copy() {
        let pending = AccountFactory::dummy_account();
        let verified_by_another = pending
            .confirm(CodeValidation::new(123_123).expect("invariante: código de prueba válido"))
            .expect("invariante: el código de dummy_account confirma");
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

    #[test]
    fn fails_with_unexpected_when_save_fails() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([AccountFactory::dummy_account()])
                .failing_on(AccountOperation::Save),
        );

        let result = verify_with(repo, valid_command());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }
}
