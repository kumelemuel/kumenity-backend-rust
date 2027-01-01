use argon2::{
    Argon2,
    password_hash::{self, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
};
use bizmoune_application::ports::outbound::password_hashing_service::PasswordHashingService;
use bizmoune_domain::model::account::hashed_password::HashedPassword;
use kernel::{BoxFuture, Fault};
use rand::rngs::OsRng;

/// `PasswordHashingService` with Argon2 (default parameters, random salt).
///
/// Any Argon2 error is a `Fault` (RS-2.4): hashing that fails, or a stored
/// hash it cannot read or that is incomplete, which is corrupt persisted
/// data. Only a password that does not match is an answer, `Ok(false)`.
///
/// Argon2 costs tens of milliseconds of CPU on purpose, so it runs on tokio's
/// blocking pool, never on an executor worker (RS-3).
pub struct Argon2PasswordHashingAdapter {
    argon2: Argon2<'static>,
}

impl Default for Argon2PasswordHashingAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl Argon2PasswordHashingAdapter {
    pub fn new() -> Self {
        Self {
            argon2: Argon2::default(),
        }
    }
}

impl PasswordHashingService for Argon2PasswordHashingAdapter {
    fn hash<'a>(&'a self, raw_password: &'a str) -> BoxFuture<'a, Result<HashedPassword, Fault>> {
        // `spawn_blocking` asks for `'static`: what is borrowed is cloned.
        let (argon2, raw_password) = (self.argon2.clone(), raw_password.to_owned());
        Box::pin(async move { blocking(move || hash_with(&argon2, &raw_password)).await? })
    }

    fn verify<'a>(
        &'a self,
        password: &'a str,
        hashed_password: &'a HashedPassword,
    ) -> BoxFuture<'a, Result<bool, Fault>> {
        let (argon2, password, hashed_password) = (
            self.argon2.clone(),
            password.to_owned(),
            hashed_password.clone(),
        );
        Box::pin(async move {
            blocking(move || verify_with(&argon2, &password, &hashed_password)).await?
        })
    }
}

fn hash_with(argon2: &Argon2<'static>, raw_password: &str) -> Result<HashedPassword, Fault> {
    let salt = SaltString::generate(&mut OsRng);

    let phc = argon2
        .hash_password(raw_password.as_bytes(), &salt)
        .map_err(|e| fault("hashing failed", e))?
        .to_string();
    // A PHC string from Argon2 carries the algorithm, the parameters, the
    // salt and the output: always longer than `HashedPassword` asks.
    Ok(HashedPassword::new(phc).expect("invariante: un hash PHC de Argon2 es un HashedPassword"))
}

fn verify_with(
    argon2: &Argon2<'static>,
    password: &str,
    hashed_password: &HashedPassword,
) -> Result<bool, Fault> {
    let parsed_hash = PasswordHash::new(hashed_password.value())
        .map_err(|e| fault("stored hash is unreadable", e))?;
    // `verify_password` answers `Error::Password` also when the salt or
    // the output is missing: that is corrupt data, not a wrong password.
    if parsed_hash.salt.is_none() || parsed_hash.hash.is_none() {
        return Err(Fault::new("argon2: stored hash is incomplete"));
    }

    match argon2.verify_password(password.as_bytes(), &parsed_hash) {
        Ok(()) => Ok(true),
        Err(password_hash::Error::Password) => Ok(false),
        Err(other) => Err(fault("verification failed", other)),
    }
}

/// Runs `work` on tokio's blocking pool (the "Adaptador bloqueante" recipe of
/// the stack). `spawn_blocking` answers `Err(JoinError)` when the task panics
/// or is cancelled. A panic is a broken invariant (RS-2): it is raised again,
/// as if the work had run inline, and the last net at the edge catches it.
/// A cancellation (the runtime shuts down) is a technical failure: a `Fault`
/// with a fixed message, without the text of the `JoinError`, which could
/// carry data of the work (here, of a password).
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, Fault> {
    match tokio::task::spawn_blocking(work).await {
        Ok(value) => Ok(value),
        Err(error) if error.is_panic() => std::panic::resume_unwind(error.into_panic()),
        Err(_) => Err(Fault::new("argon2: blocking task cancelled")),
    }
}

/// `password_hash::Error` does not implement `std::error::Error` without the
/// crate's `std` feature, so `?` cannot convert it: the message goes into
/// the `Fault`, with context. It never carries the password; at most, a
/// character of the stored salt, which is public in the PHC format.
fn fault(context: &str, error: password_hash::Error) -> Fault {
    Fault::new(format!("argon2: {context}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bizmoune_application::{password_hashing_service_contract, testing::block_on};
    use std::{
        future::{Future, poll_fn},
        panic::{AssertUnwindSafe, catch_unwind},
        pin::pin,
        time::{Duration, Instant},
    };

    /// Runs a future on a real, single-threaded tokio runtime (RS-3): the
    /// adapter hashes on tokio's blocking pool, which `block_on` lacks.
    fn on_tokio<F: Future>(future: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("invariante: el runtime de tokio de los tests arranca")
            .block_on(future)
    }

    password_hashing_service_contract! {
        new_service: Argon2PasswordHashingAdapter::new(),
        run: on_tokio,
    }

    /// Message of a panic caught with `catch_unwind`.
    fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
        payload
            .downcast_ref::<String>()
            .map(String::as_str)
            .or_else(|| payload.downcast_ref::<&str>().copied())
            .unwrap_or_default()
    }

    /// Awaits `future` on the runtime and answers its output, how long it
    /// took and its longest single `poll`: how long it held the executor.
    async fn timed<F: Future>(future: F) -> (F::Output, Duration, Duration) {
        let mut future = pin!(future);
        let mut longest_poll = Duration::ZERO;
        let start = Instant::now();
        let output = poll_fn(|context| {
            let poll_start = Instant::now();
            let poll = future.as_mut().poll(context);
            longest_poll = longest_poll.max(poll_start.elapsed());
            poll
        })
        .await;
        (output, start.elapsed(), longest_poll)
    }

    /// RS-3: Argon2 runs on the blocking pool, so no `poll` holds the
    /// executor for the cost of the hash. Run inline, a single `poll` would
    /// take (almost) all of it.
    fn assert_does_not_block_the_executor(total: Duration, longest_poll: Duration) {
        assert!(
            longest_poll * 10 < total,
            "one poll held the executor {longest_poll:?} of {total:?}"
        );
    }

    #[test]
    fn hash_does_not_block_the_executor() {
        let adapter = Argon2PasswordHashingAdapter::new();

        let (hashed, total, longest_poll) = on_tokio(timed(adapter.hash("password")));

        hashed.expect("invariante: Argon2 sano");
        assert_does_not_block_the_executor(total, longest_poll);
    }

    #[test]
    fn verify_does_not_block_the_executor() {
        let adapter = Argon2PasswordHashingAdapter::new();
        let hashed = on_tokio(adapter.hash("password")).expect("invariante: Argon2 sano");

        let (verified, total, longest_poll) = on_tokio(timed(adapter.verify("password", &hashed)));

        assert!(verified.expect("invariante: Argon2 sano"));
        assert_does_not_block_the_executor(total, longest_poll);
    }

    /// Without a tokio runtime there is no blocking pool: `spawn_blocking`
    /// panics instead of hashing inline.
    #[test]
    fn hash_needs_a_runtime() {
        let adapter = Argon2PasswordHashingAdapter::new();

        let outcome = catch_unwind(AssertUnwindSafe(|| block_on(adapter.hash("password"))));

        let payload = outcome.expect_err("sin runtime, spawn_blocking entra en pánico");
        assert!(panic_message(payload.as_ref()).contains("runtime"));
    }

    /// A broken invariant on the pool is still a panic (RS-2), not a `Fault`.
    #[test]
    fn a_panic_on_the_blocking_pool_is_raised_again() {
        let outcome =
            catch_unwind(|| on_tokio(blocking(|| -> u8 { panic!("invariante: roto en el pool") })));

        let payload = outcome.expect_err("el pánico del pool vuelve a lanzarse");
        assert_eq!(
            panic_message(payload.as_ref()),
            "invariante: roto en el pool"
        );
    }
}
