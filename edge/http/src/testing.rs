//! The doubles of `RateLimiter` and its contract battery (TDD-2), for the
//! tests of this crate and, with the `testing` feature, of other crates.

use super::rate_limit::{RateDecision, RateLimit, RateLimiter};
use kernel::{BoxFuture, Fault};
use std::{collections::HashMap, future::ready, sync::Mutex};

/// Double of `RateLimiter` with state (TDD-2: `Fake`): counts the attempts
/// of each key and never ends a window, so time does not matter. Limited,
/// it answers the whole window as `retry_after`. `failing()` answers a
/// `Fault` to every attempt.
#[derive(Default)]
pub struct FakeRateLimiterAdapter {
    attempts: Mutex<HashMap<String, u32>>,
    failing: bool,
}

impl FakeRateLimiterAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Simulates a store that cannot answer (tree B).
    pub fn failing() -> Self {
        Self {
            failing: true,
            ..Self::default()
        }
    }
}

impl RateLimiter for FakeRateLimiterAdapter {
    fn attempt<'a>(
        &'a self,
        key: &'a str,
        limit: RateLimit,
    ) -> BoxFuture<'a, Result<RateDecision, Fault>> {
        if self.failing {
            return Box::pin(ready(Err(Fault::new("fake rate limiter outage"))));
        }
        let mut attempts = self
            .attempts
            .lock()
            .expect("invariante: mutex sin envenenar");
        let count = attempts.entry(key.to_owned()).or_insert(0);
        let decision = if *count >= limit.max().get() {
            RateDecision::Limited {
                retry_after: limit.window(),
            }
        } else {
            *count += 1;
            RateDecision::Allowed
        };
        Box::pin(ready(Ok(decision)))
    }
}

/// Double of `RateLimiter` that records (TDD-2: `Spy`): answers as a
/// `FakeRateLimiterAdapter` and records each attempt's key and limit, in
/// order. `failing()` answers a `Fault` to every attempt, and records it too.
#[derive(Default)]
pub struct SpyRateLimiterAdapter {
    inner: FakeRateLimiterAdapter,
    attempts: Mutex<Vec<(String, RateLimit)>>,
}

impl SpyRateLimiterAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Simulates a store that cannot answer (tree B).
    pub fn failing() -> Self {
        Self {
            inner: FakeRateLimiterAdapter::failing(),
            ..Self::default()
        }
    }

    /// The key and the limit of every attempt, in order.
    pub fn attempts(&self) -> Vec<(String, RateLimit)> {
        self.attempts
            .lock()
            .expect("invariante: mutex sin envenenar")
            .clone()
    }
}

impl RateLimiter for SpyRateLimiterAdapter {
    fn attempt<'a>(
        &'a self,
        key: &'a str,
        limit: RateLimit,
    ) -> BoxFuture<'a, Result<RateDecision, Fault>> {
        self.attempts
            .lock()
            .expect("invariante: mutex sin envenenar")
            .push((key.to_owned(), limit));
        self.inner.attempt(key, limit)
    }
}

/// The contract of `RateLimiter`: what the HTTP adapters rely on. Every
/// adapter and double passes it; a future shared store too (D31).
pub mod contracts {
    use super::super::rate_limit::{RateDecision, RateLimit, RateLimiter};
    use std::{num::NonZeroU32, time::Duration};

    fn limit(max: u32) -> RateLimit {
        RateLimit::per_minute(NonZeroU32::new(max).expect("invariante: límite de prueba > 0"))
    }

    /// Checking and recording go together: up to `max` attempts pass.
    pub async fn allows_up_to_the_limit<L: RateLimiter>(new_limiter: impl Fn() -> L) {
        let limiter = new_limiter();

        for n in 0..3 {
            let decision = limiter.attempt("contract:k", limit(3)).await;
            assert_eq!(decision.ok(), Some(RateDecision::Allowed), "attempt {n}");
        }
    }

    /// Over the limit: `Limited`, with a wait within the window.
    pub async fn limits_over_the_limit_within_the_window<L: RateLimiter>(
        new_limiter: impl Fn() -> L,
    ) {
        let limiter = new_limiter();
        let _ = limiter.attempt("contract:k", limit(1)).await;

        let decision = limiter.attempt("contract:k", limit(1)).await;

        match decision {
            Ok(RateDecision::Limited { retry_after }) => assert!(
                retry_after > Duration::ZERO && retry_after <= limit(1).window(),
                "{retry_after:?}"
            ),
            other => panic!("expected Limited, got {other:?}"),
        }
    }

    /// A limited attempt is not recorded: it does not push the next one
    /// further.
    pub async fn a_limited_attempt_does_not_spend_another_key<L: RateLimiter>(
        new_limiter: impl Fn() -> L,
    ) {
        let limiter = new_limiter();
        let _ = limiter.attempt("contract:a", limit(1)).await;
        let _ = limiter.attempt("contract:a", limit(1)).await;

        let other = limiter.attempt("contract:b", limit(1)).await;

        assert_eq!(other.ok(), Some(RateDecision::Allowed));
    }

    /// A double in `failing()` answers a `Fault`, never `Allowed`.
    pub async fn a_failing_limiter_answers_a_fault<L: RateLimiter>(failing: impl Fn() -> L) {
        let limiter = failing();

        assert!(limiter.attempt("contract:k", limit(1)).await.is_err());
    }
}

/// Generates a `#[test]` per case of the contract for an adapter. `run`
/// executes the future of each case; `failing`, if given, builds the
/// adapter that cannot answer.
#[macro_export]
macro_rules! rate_limiter_contract {
    (new_limiter: $new:expr, run: $run:expr $(, failing: $failing:expr)? $(,)?) => {
        mod rate_limiter_contract {
            #[allow(unused_imports)]
            use super::*;
            use $crate::testing::contracts as contract;

            #[test]
            fn allows_up_to_the_limit() {
                ($run)(contract::allows_up_to_the_limit(|| $new));
            }

            #[test]
            fn limits_over_the_limit_within_the_window() {
                ($run)(contract::limits_over_the_limit_within_the_window(|| $new));
            }

            #[test]
            fn a_limited_attempt_does_not_spend_another_key() {
                ($run)(contract::a_limited_attempt_does_not_spend_another_key(|| $new));
            }

            $(
                #[test]
                fn a_failing_limiter_answers_a_fault() {
                    ($run)(contract::a_failing_limiter_answers_a_fault(|| $failing));
                }
            )?
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        pin::pin,
        task::{Context, Poll, Waker},
    };

    pub(crate) fn now_or_never<F: Future>(future: F) -> F::Output {
        match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("invariante: el doble responde de inmediato"),
        }
    }

    crate::rate_limiter_contract! {
        new_limiter: FakeRateLimiterAdapter::new(),
        run: now_or_never,
        failing: FakeRateLimiterAdapter::failing(),
    }

    mod spy {
        use super::*;

        crate::rate_limiter_contract! {
            new_limiter: SpyRateLimiterAdapter::new(),
            run: now_or_never,
            failing: SpyRateLimiterAdapter::failing(),
        }
    }
}
