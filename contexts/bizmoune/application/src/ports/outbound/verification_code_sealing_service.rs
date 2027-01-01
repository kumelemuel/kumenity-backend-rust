use bizmoune_domain::model::account::{
    account_id::AccountId, code_validation::CodeValidation, sealed_code::SealedCode,
};
use kernel::{BoxFuture, Fault};

/// Seals a verification code for its delivery, and opens it again (D48).
/// The event of a new code waits in the outbox until it is delivered, and
/// the code must not wait there in clear (D24): the outbox keeps it sealed,
/// and only whoever holds the key opens it.
///
/// It is sealed for `account`: a sealed code only opens for the account it
/// was sealed for. That binding, like the key, is a property of the keyed
/// adapter, tested there.
///
/// The port declares no errors (ERR-3): a technical failure, and a sealed
/// code that does not open (another key, another account, altered bytes),
/// are a `Fault`, which never carries the code nor the key.
pub trait VerificationCodeSealingService: Send + Sync {
    fn seal<'a>(
        &'a self,
        account: &'a AccountId,
        code: &'a CodeValidation,
    ) -> BoxFuture<'a, Result<SealedCode, Fault>>;

    fn open<'a>(
        &'a self,
        account: &'a AccountId,
        sealed: &'a SealedCode,
    ) -> BoxFuture<'a, Result<CodeValidation, Fault>>;
}
