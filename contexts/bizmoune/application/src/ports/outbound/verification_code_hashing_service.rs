use bizmoune_domain::model::account::{
    account_id::AccountId, code_digest::CodeDigest, code_validation::CodeValidation,
};
use kernel::{BoxFuture, Fault};

/// Turns the verification code of an account into the keyed digest the
/// account keeps (D24): the code is not stored, and without the key its
/// digest cannot be checked against the million possible codes. The digest
/// is computed for `account`: a keyed adapter binds it (D24), so equal
/// digests do not reveal that two accounts wait for the same code. That
/// binding, like the key, is a property of the adapter, tested there, not of
/// the contract. `RegisterAccountHandler` and
/// `ResendVerificationCodeHandler` hash the code they issue for the account;
/// `VerifyAccountHandler`, the one submitted, for the account it checks.
///
/// The port declares no errors (ERR-3): any technical failure is a `Fault`,
/// which never carries the code, the digest nor the key.
pub trait VerificationCodeHashingService: Send + Sync {
    fn hash<'a>(
        &'a self,
        account: &'a AccountId,
        code: &'a CodeValidation,
    ) -> BoxFuture<'a, Result<CodeDigest, Fault>>;
}
