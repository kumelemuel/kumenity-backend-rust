use super::{
    super::super::{
        errors::{conflict::Conflict, validation::Validation},
        ports::{
            inbound::register_account_use_case::RegisterAccountUseCase,
            outbound::{
                account_repository::AccountRepository, dtos::account_payloads::AccountInsertion,
                password_hashing_service::PasswordHashingService,
                verification_code_delivery_gateway::VerificationCodeDeliveryGateway,
            },
        },
        workflows::issue_verification_code::IssueVerificationCodeWorkflow,
    },
    PasswordRejection, RegisterAccountCommand, RegisterAccountError, RegisterAccountField,
    RegisterAccountResource, RegisterAccountResponse,
};
use bizmoune_domain::{
    errors::{
        AccountCreationError, EmailError, UsernameError, password_policy::PasswordPolicyError,
    },
    model::account::{Account, account_factory::AccountFactory, account_id::AccountId},
};
use kernel::{BoxFuture, Failure, FaultReporter, IdGenerator};
use std::sync::Arc;

/// Orchestrates (HEX-7): asks the factory for a draft, checks for conflicts
/// with its normalized values, hashes, takes the id from its port and a new
/// verification code from `IssueVerificationCodeWorkflow`, creates the
/// account with the code's digest (D24), saves it, delivers the code and
/// maps it.
///
/// The order is fixed by `apps/oasis/tests/`: the factory's rules (password,
/// username, email), then the email conflict, then the username conflict.
pub struct RegisterAccountHandler {
    account_repository: Arc<dyn AccountRepository>,
    password_hasher: Arc<dyn PasswordHashingService>,
    id_generator: Arc<dyn IdGenerator>,
    code_issuance: Arc<IssueVerificationCodeWorkflow>,
    code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
    /// D32: the only `Fault` this use case reports instead of returning
    /// (see `execute`). A deviation accepted from ERR-4, which leaves the
    /// `FaultReporter` to the global handler.
    faults: Arc<dyn FaultReporter>,
}

impl RegisterAccountHandler {
    pub fn new(
        account_repository: Arc<dyn AccountRepository>,
        password_hasher: Arc<dyn PasswordHashingService>,
        id_generator: Arc<dyn IdGenerator>,
        code_issuance: Arc<IssueVerificationCodeWorkflow>,
        code_delivery: Arc<dyn VerificationCodeDeliveryGateway>,
        faults: Arc<dyn FaultReporter>,
    ) -> Self {
        Self {
            account_repository,
            password_hasher,
            id_generator,
            code_issuance,
            code_delivery,
            faults,
        }
    }
}

impl RegisterAccountUseCase for RegisterAccountHandler {
    fn execute(
        &self,
        cmd: RegisterAccountCommand,
    ) -> BoxFuture<'_, Result<RegisterAccountResponse, Failure<RegisterAccountError>>> {
        Box::pin(async move {
            // Domain errors → flat leaf of the contract, by variant (ERR-2). The
            // draft comes first: password, then format, then conflict.
            let draft =
                AccountFactory::draft(cmd.username, cmd.email, &cmd.password).map_err(|error| {
                    let field = match error {
                        AccountCreationError::Password(PasswordPolicyError::TooShort) => {
                            RegisterAccountField::Password(PasswordRejection::TooShort)
                        }
                        AccountCreationError::Username(UsernameError::Invalid) => {
                            RegisterAccountField::Username
                        }
                        AccountCreationError::Email(EmailError::Invalid) => {
                            RegisterAccountField::Email
                        }
                    };
                    Failure::expected(Validation { field })
                })?;

            // Uniqueness is looked up with the normalized values of the draft,
            // the same ones the account is saved with (HEX-7.1). `find_*` answers
            // an Option; this use case decides that existing is a conflict
            // (ERR-1). `?` propagates the `Fault` as tree B.
            if self
                .account_repository
                .find_by_email(draft.email().value())
                .await?
                .is_some()
            {
                return Err(Failure::expected(Conflict {
                    resource: RegisterAccountResource::Email,
                }));
            }

            if self
                .account_repository
                .find_by_username(draft.username())
                .await?
                .is_some()
            {
                return Err(Failure::expected(Conflict {
                    resource: RegisterAccountResource::Username,
                }));
            }

            let hashed_password = self.password_hasher.hash(&cmd.password).await?;

            let id = AccountId::new(self.id_generator.next_id());
            // D24: the account keeps the digest, bound to its id; the code
            // exists only to be delivered.
            let issued = self.code_issuance.run(&id).await?;
            let account =
                Account::create(id, draft, hashed_password, issued.digest, issued.issued_at);

            // The reads above only fail fast; the guarantee is the answer of
            // `insert` (PER-3).
            let resource = match self.account_repository.insert(&account).await? {
                AccountInsertion::Inserted => None,
                AccountInsertion::EmailTaken => Some(RegisterAccountResource::Email),
                AccountInsertion::UsernameTaken => Some(RegisterAccountResource::Username),
            };
            if let Some(resource) = resource {
                return Err(Failure::expected(Conflict { resource }));
            }

            // D23: the code travels out of band, only to an inserted account.
            // D32: the account is already saved, so a failed delivery does not
            // change the answer. Its `Fault` is reported here, not returned
            // (it would be a 500 for a registration that happened), and the
            // user asks for a resend. The `Fault` of the gateway never carries
            // the code (port contract).
            if let Err(fault) = self
                .code_delivery
                .deliver(account.email(), &issued.code)
                .await
            {
                self.faults.report(&fault);
            }

            Ok(RegisterAccountResponse {
                id: account.id().as_str().to_owned(),
                username: account.username().value().to_owned(),
                email: account.email().value().to_owned(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::super::super::testing::{
            AccountOperation, FakeAccountAdapter, FakeClockAdapter, FixedIdGeneratorAdapter,
            FixedPasswordHashingAdapter, FixedVerificationCodeAdapter, PasswordHashingOperation,
            SpyFaultReporterAdapter, SpyVerificationCodeDeliveryAdapter,
            SpyVerificationCodeHashingAdapter, block_on,
        },
        *,
    };
    use bizmoune_domain::model::account::{
        account_status::AccountStatus, hashed_password::HashedPassword, pending_code::PendingCode,
    };
    use std::time::{Duration, SystemTime};

    type Outcome = Result<RegisterAccountResponse, Failure<RegisterAccountError>>;

    fn valid_input() -> RegisterAccountCommand {
        with("john_doe", "john@example.com", "password123456789")
    }

    fn with(username: &str, email: &str, password: &str) -> RegisterAccountCommand {
        RegisterAccountCommand {
            username: username.to_string(),
            email: email.to_string(),
            password: password.to_string(),
        }
    }

    const ID: &str = "acc-1";

    const CODE: u32 = 456_456;

    /// The clock's `now` during each registration.
    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_123)
    }

    /// Issues `codes` with the hashing double, at `now()`.
    fn issuing(codes: FixedVerificationCodeAdapter) -> Arc<IssueVerificationCodeWorkflow> {
        Arc::new(IssueVerificationCodeWorkflow::new(
            Arc::new(codes),
            Arc::new(SpyVerificationCodeHashingAdapter::new()),
            Arc::new(FakeClockAdapter::at(now())),
        ))
    }

    const HASH: &str =
        "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

    fn registered(username: &str, email: &str) -> Account {
        let draft =
            AccountFactory::draft(username.to_string(), email.to_string(), "password123456789")
                .expect("invariante: borrador de prueba válido");
        Account::create(
            AccountId::new(format!("id-{username}")),
            draft,
            HashedPassword::new(HASH.to_string()).expect("invariante: hash de prueba válido"),
            SpyVerificationCodeHashingAdapter::digest_of(CODE),
            now(),
        )
    }

    fn register_with(repo: Arc<FakeAccountAdapter>, input: RegisterAccountCommand) -> Outcome {
        register_delivering(
            repo,
            Arc::new(SpyVerificationCodeDeliveryAdapter::new()),
            Arc::new(SpyFaultReporterAdapter::new()),
            input,
        )
    }

    fn register_delivering(
        repo: Arc<FakeAccountAdapter>,
        delivery: Arc<SpyVerificationCodeDeliveryAdapter>,
        faults: Arc<SpyFaultReporterAdapter>,
        input: RegisterAccountCommand,
    ) -> Outcome {
        block_on(
            RegisterAccountHandler::new(
                repo,
                Arc::new(FixedPasswordHashingAdapter::new()),
                Arc::new(FixedIdGeneratorAdapter(ID)),
                issuing(FixedVerificationCodeAdapter::new(CODE)),
                delivery,
                faults,
            )
            .execute(input),
        )
    }

    /// D23: the registration hands exactly one code to the delivery, the
    /// generated one, to the email as registered (normalized), and reports
    /// nothing.
    #[test]
    fn delivers_the_generated_code_once_to_the_registered_email() {
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());
        let faults = Arc::new(SpyFaultReporterAdapter::new());

        let result = register_delivering(
            Arc::new(FakeAccountAdapter::empty()),
            delivery.clone(),
            faults.clone(),
            with("john_doe", "  John@Example.COM ", "password123456789"),
        );

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(
            delivery.deliveries(),
            [("john@example.com".to_string(), CODE)]
        );
        assert_eq!(faults.reported(), Vec::<String>::new());
    }

    /// D32: the account is already saved, so a failed delivery does not
    /// change the answer; its `Fault` goes to the `FaultReporter`, and the
    /// user asks for a resend (work 2b).
    #[test]
    fn responds_ok_and_reports_the_fault_when_the_delivery_fails() {
        let repo = Arc::new(FakeAccountAdapter::empty());
        let faults = Arc::new(SpyFaultReporterAdapter::new());

        let result = register_delivering(
            repo.clone(),
            Arc::new(SpyVerificationCodeDeliveryAdapter::failing()),
            faults.clone(),
            valid_input(),
        );

        assert!(result.is_ok(), "{result:?}");
        assert_eq!(repo.saved().len(), 1);
        assert_eq!(
            faults.reported(),
            ["spy verification code delivery outage".to_string()]
        );
    }

    /// Only an inserted account gets a code: a conflict answered by
    /// `insert` delivers nothing.
    #[test]
    fn does_not_deliver_when_insert_answers_a_conflict() {
        let delivery = Arc::new(SpyVerificationCodeDeliveryAdapter::new());
        let repo = Arc::new(
            FakeAccountAdapter::containing([registered("other", "john@example.com")]).stale_reads(),
        );

        let result = register_delivering(
            repo,
            delivery.clone(),
            Arc::new(SpyFaultReporterAdapter::new()),
            valid_input(),
        );

        assert!(result.is_err(), "{result:?}");
        assert_eq!(delivery.deliveries(), Vec::<(String, u32)>::new());
    }

    #[test]
    fn register_account_successfully() {
        let result = register_with(Arc::new(FakeAccountAdapter::empty()), valid_input());

        assert!(result.is_ok(), "{result:?}");
    }

    #[test]
    fn registers_with_the_generated_id() {
        let repo = Arc::new(FakeAccountAdapter::empty());

        let response = register_with(repo.clone(), valid_input()).expect("registro válido");

        assert_eq!(response.id, ID);
        let saved = block_on(repo.find_by_email("john@example.com"))
            .expect("invariante: el Fake vacío no falla")
            .expect("la cuenta quedó guardada");
        assert_eq!(saved.id().as_str(), ID);
    }

    /// D24: the digest of the code is bound to the new account, by the id
    /// it is inserted with.
    #[test]
    fn hashes_the_code_for_the_generated_id() {
        let hasher = Arc::new(SpyVerificationCodeHashingAdapter::new());
        let issuance = Arc::new(IssueVerificationCodeWorkflow::new(
            Arc::new(FixedVerificationCodeAdapter::new(CODE)),
            hasher.clone(),
            Arc::new(FakeClockAdapter::at(now())),
        ));

        block_on(
            RegisterAccountHandler::new(
                Arc::new(FakeAccountAdapter::empty()),
                Arc::new(FixedPasswordHashingAdapter::new()),
                Arc::new(FixedIdGeneratorAdapter(ID)),
                issuance,
                Arc::new(SpyVerificationCodeDeliveryAdapter::new()),
                Arc::new(SpyFaultReporterAdapter::new()),
            )
            .execute(valid_input()),
        )
        .expect("registro válido");

        assert_eq!(hasher.hashed_for(), vec![AccountId::new(ID.to_string())]);
    }

    /// D24, D25: the account keeps the digest of the generated code,
    /// issued now and with no failed attempts; never the code.
    #[test]
    fn registers_pending_verification_with_the_digest_of_the_generated_code() {
        let repo = Arc::new(FakeAccountAdapter::empty());

        register_with(repo.clone(), valid_input()).expect("registro válido");

        let saved = block_on(repo.find_by_email("john@example.com"))
            .expect("invariante: el Fake vacío no falla")
            .expect("la cuenta quedó guardada");
        assert_eq!(
            *saved.status(),
            AccountStatus::Registered {
                pending: PendingCode::issue(
                    SpyVerificationCodeHashingAdapter::digest_of(CODE),
                    now(),
                ),
            }
        );
    }

    #[test]
    fn fails_with_unexpected_when_generate_fails() {
        let repo = Arc::new(FakeAccountAdapter::empty());
        let use_case = RegisterAccountHandler::new(
            repo.clone(),
            Arc::new(FixedPasswordHashingAdapter::new()),
            Arc::new(FixedIdGeneratorAdapter(ID)),
            issuing(FixedVerificationCodeAdapter::failing()),
            Arc::new(SpyVerificationCodeDeliveryAdapter::new()),
            Arc::new(SpyFaultReporterAdapter::new()),
        );

        let result = block_on(use_case.execute(valid_input()));

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
        assert!(
            block_on(repo.find_by_email("john@example.com"))
                .expect("invariante: el Fake vacío no falla")
                .is_none(),
            "no account is saved without its code"
        );
    }

    #[test]
    fn fails_with_validation_on_invalid_username() {
        let result = register_with(
            Arc::new(FakeAccountAdapter::empty()),
            with("", "john@example.com", "password123456789"),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Validation(
                    Validation {
                        field: RegisterAccountField::Username
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_validation_on_invalid_email() {
        let result = register_with(
            Arc::new(FakeAccountAdapter::empty()),
            with("john_doe", "invalid-email", "password123456789"),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Validation(
                    Validation {
                        field: RegisterAccountField::Email
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_when_password_is_too_short() {
        let result = register_with(
            Arc::new(FakeAccountAdapter::empty()),
            with("john_doe", "john@example.com", "1234567"),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Validation(
                    Validation {
                        field: RegisterAccountField::Password(PasswordRejection::TooShort)
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_conflict_on_taken_email() {
        let repo = Arc::new(FakeAccountAdapter::containing([registered(
            "other_user",
            "john@example.com",
        )]));

        let result = register_with(repo, valid_input());

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Conflict(
                    Conflict {
                        resource: RegisterAccountResource::Email
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_conflict_on_taken_username() {
        let repo = Arc::new(FakeAccountAdapter::containing([registered(
            "john_doe",
            "other@example.com",
        )]));

        let result = register_with(repo, valid_input());

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Conflict(
                    Conflict {
                        resource: RegisterAccountResource::Username
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_conflict_when_email_differs_only_in_case() {
        let repo = Arc::new(FakeAccountAdapter::containing([registered(
            "other_user",
            "john@example.com",
        )]));

        let result = register_with(
            repo,
            with("john_doe", " John@Example.COM ", "password123456789"),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Conflict(
                    Conflict {
                        resource: RegisterAccountResource::Email
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_conflict_when_username_differs_only_in_surrounding_spaces() {
        let repo = Arc::new(FakeAccountAdapter::containing([registered(
            "john_doe",
            "other@example.com",
        )]));

        let result = register_with(
            repo,
            with("  john_doe ", "john@example.com", "password123456789"),
        );

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Conflict(
                    Conflict {
                        resource: RegisterAccountResource::Username
                    }
                )))
            ),
            "{result:?}"
        );
    }

    /// The username is unique by its key, not by its casing (D13 b).
    #[test]
    fn fails_with_conflict_when_username_differs_only_in_casing() {
        let repo = Arc::new(FakeAccountAdapter::containing([registered(
            "Ana",
            "other@example.com",
        )]));

        let result = register_with(repo, with("ana", "ana@example.com", "password123456789"));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Conflict(
                    Conflict {
                        resource: RegisterAccountResource::Username
                    }
                )))
            ),
            "{result:?}"
        );
    }

    /// The username is unique by its key, which composes the decomposed
    /// accents (D33).
    #[test]
    fn fails_with_conflict_when_username_differs_only_in_normalization() {
        let repo = Arc::new(FakeAccountAdapter::containing([registered(
            "Jos\u{e9}",
            "other@example.com",
        )]));

        let result = register_with(
            repo,
            with("Jose\u{301}", "jose@example.com", "password123456789"),
        );

        assert_username_conflict(&result);
    }

    /// The key folds «ß» into «ss» (D33).
    #[test]
    fn fails_with_conflict_when_username_differs_only_in_case_folding() {
        let repo = Arc::new(FakeAccountAdapter::containing([registered(
            "Straße",
            "other@example.com",
        )]));

        let result = register_with(
            repo,
            with("Strasse", "strasse@example.com", "password123456789"),
        );

        assert_username_conflict(&result);
    }

    fn assert_username_conflict(result: &Outcome) {
        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Conflict(
                    Conflict {
                        resource: RegisterAccountResource::Username
                    }
                )))
            ),
            "{result:?}"
        );
    }

    /// Format before conflict: `register_rejects_invalid_username_before_checking_taken_email`.
    #[test]
    fn fails_with_validation_on_invalid_username_before_checking_taken_email() {
        let repo = Arc::new(FakeAccountAdapter::containing([registered(
            "other_user",
            "john@example.com",
        )]));

        let result = register_with(repo, with("ab", "john@example.com", "password123456789"));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Validation(
                    Validation {
                        field: RegisterAccountField::Username
                    }
                )))
            ),
            "{result:?}"
        );
    }

    /// Password before conflict, as in
    /// `register_validates_password_before_username_and_email`.
    #[test]
    fn fails_with_validation_on_short_password_before_checking_taken_email() {
        let repo = Arc::new(FakeAccountAdapter::containing([registered(
            "other_user",
            "john@example.com",
        )]));

        let result = register_with(repo, with("john_doe", "john@example.com", "1234567"));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Validation(
                    Validation {
                        field: RegisterAccountField::Password(PasswordRejection::TooShort)
                    }
                )))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_with_unexpected_when_find_by_email_fails() {
        let result = register_with(Arc::new(FakeAccountAdapter::failing()), valid_input());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    #[test]
    fn fails_with_unexpected_when_find_by_username_fails() {
        let repo =
            Arc::new(FakeAccountAdapter::empty().failing_on(AccountOperation::FindByUsername));

        let result = register_with(repo, valid_input());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    #[test]
    fn fails_with_unexpected_when_insert_fails() {
        let repo = Arc::new(FakeAccountAdapter::empty().failing_on(AccountOperation::Insert));

        let result = register_with(repo, valid_input());

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    /// The reads only fail fast: another registration can take the email
    /// between the read and the insert, and the answer of `insert` decides
    /// (PER-3).
    #[test]
    fn an_email_taken_between_the_read_and_the_insert_is_a_conflict() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([registered("other_user", "john@example.com")])
                .stale_reads(),
        );

        let result = register_with(repo.clone(), valid_input());

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Conflict(
                    Conflict {
                        resource: RegisterAccountResource::Email
                    }
                )))
            ),
            "{result:?}"
        );
        assert_eq!(repo.saved().len(), 1);
    }

    /// Same as the email, for the username.
    #[test]
    fn a_username_taken_between_the_read_and_the_insert_is_a_conflict() {
        let repo = Arc::new(
            FakeAccountAdapter::containing([registered("JOHN_DOE", "other@example.com")])
                .stale_reads(),
        );

        let result = register_with(repo.clone(), valid_input());

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Conflict(
                    Conflict {
                        resource: RegisterAccountResource::Username
                    }
                )))
            ),
            "{result:?}"
        );
        assert_eq!(repo.saved().len(), 1);
    }

    #[test]
    fn fails_with_unexpected_when_hash_fails() {
        let hasher =
            Arc::new(FixedPasswordHashingAdapter::new().failing_on(PasswordHashingOperation::Hash));
        let use_case = RegisterAccountHandler::new(
            Arc::new(FakeAccountAdapter::empty()),
            hasher,
            Arc::new(FixedIdGeneratorAdapter(ID)),
            issuing(FixedVerificationCodeAdapter::new(CODE)),
            Arc::new(SpyVerificationCodeDeliveryAdapter::new()),
            Arc::new(SpyFaultReporterAdapter::new()),
        );

        let result = block_on(use_case.execute(valid_input()));

        assert!(matches!(result, Err(Failure::Unexpected(_))), "{result:?}");
    }

    /// The policy runs before the hash: a rejected password never reaches the
    /// hasher, so a hasher that would fail is not called.
    #[test]
    fn rejects_the_password_before_hashing_it() {
        let hasher =
            Arc::new(FixedPasswordHashingAdapter::new().failing_on(PasswordHashingOperation::Hash));
        let use_case = RegisterAccountHandler::new(
            Arc::new(FakeAccountAdapter::empty()),
            hasher,
            Arc::new(FixedIdGeneratorAdapter(ID)),
            issuing(FixedVerificationCodeAdapter::new(CODE)),
            Arc::new(SpyVerificationCodeDeliveryAdapter::new()),
            Arc::new(SpyFaultReporterAdapter::new()),
        );

        let result = block_on(use_case.execute(with("john_doe", "john@example.com", "1234567")));

        assert!(
            matches!(
                result,
                Err(Failure::Expected(RegisterAccountError::Validation(
                    Validation {
                        field: RegisterAccountField::Password(PasswordRejection::TooShort)
                    }
                )))
            ),
            "{result:?}"
        );
    }
}
