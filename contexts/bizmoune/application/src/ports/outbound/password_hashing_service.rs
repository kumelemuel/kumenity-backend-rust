use bizmoune_domain::model::account::hashed_password::HashedPassword;
use kernel::{BoxFuture, Fault};

/// Hashes passwords and checks a password against a stored hash.
///
/// The port declares no errors (ERR-3): a mismatch is `Ok(false)`, an answer;
/// any technical failure (the algorithm fails, the stored hash is unreadable)
/// is a `Fault`.
///
/// `hash` answers a `HashedPassword`: a hash that is not one cannot reach
/// the account (TDD-2.7). `verify` receives one too, the account's or the
/// decoy's (R20b, R23).
pub trait PasswordHashingService: Send + Sync {
    fn hash<'a>(&'a self, password: &'a str) -> BoxFuture<'a, Result<HashedPassword, Fault>>;
    fn verify<'a>(
        &'a self,
        password: &'a str,
        hashed_password: &'a HashedPassword,
    ) -> BoxFuture<'a, Result<bool, Fault>>;
}
