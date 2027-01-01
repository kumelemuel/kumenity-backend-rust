use bizmoune_domain::model::account::{code_validation::CodeValidation, email::Email};
use kernel::{BoxFuture, Fault};

/// Hands the verification code to the owner of `email`, out of band (D23):
/// the code never travels in an HTTP response.
///
/// The port declares no errors (ERR-3): any technical failure (the mail
/// server is down, rejects the message, times out) is a `Fault`. Whoever
/// calls it decides what that failure means: in `RegisterAccount`, the
/// account is already saved and the registration still succeeds (D32).
///
/// The `Fault` never carries the code nor a credential of the adapter
/// (ERR-4).
pub trait VerificationCodeDeliveryGateway: Send + Sync {
    fn deliver<'a>(
        &'a self,
        email: &'a Email,
        code: &'a CodeValidation,
    ) -> BoxFuture<'a, Result<(), Fault>>;
}
