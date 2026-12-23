use iam_domain::model::account::{code_digest::CodeDigest, code_validation::CodeValidation};
use kernel::{BoxFuture, Fault};

/// Turns a verification code into the keyed digest the account keeps (D24):
/// the code is not stored, and without the key its digest cannot be checked
/// against the million possible codes. `RegisterAccountHandler` and
/// `ResendVerificationCodeHandler` hash the code they issue;
/// `VerifyAccountHandler`, the one submitted.
///
/// The port declares no errors (ERR-3): any technical failure is a `Fault`,
/// which never carries the code, the digest nor the key.
pub trait VerificationCodeHashingService: Send + Sync {
    fn hash<'a>(&'a self, code: &'a CodeValidation) -> BoxFuture<'a, Result<CodeDigest, Fault>>;
}
