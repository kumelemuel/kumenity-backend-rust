//! Rate limits (D31): how many attempts a key may make per window.
//!
//! Applied in the HTTP adapters (the `api` of each context), never in the
//! handlers: a limit protects the transport, not a business rule.

use kernel::{BoxFuture, Clock, Fault};
use std::{
    collections::HashMap,
    future::ready,
    num::NonZeroU32,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime},
};

/// At most `max` attempts per `window`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimit {
    max: NonZeroU32,
    window: Duration,
}

impl RateLimit {
    pub fn new(max: NonZeroU32, window: Duration) -> Self {
        Self { max, window }
    }

    pub fn per_minute(max: NonZeroU32) -> Self {
        Self::new(max, Duration::from_secs(60))
    }

    pub fn per_hour(max: NonZeroU32) -> Self {
        Self::new(max, Duration::from_secs(60 * 60))
    }

    pub fn max(&self) -> NonZeroU32 {
        self.max
    }

    pub fn window(&self) -> Duration {
        self.window
    }
}

/// What the limiter answers for an attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RateDecision {
    /// Within the limit: the attempt was recorded.
    Allowed,
    /// Over the limit: the attempt was not recorded. `retry_after` is how
    /// long until the window of the key ends.
    Limited { retry_after: Duration },
}

/// Checks and records an attempt of `key` against `limit`, in one step.
///
/// Each key has its own window: the caller names the key by what it limits
/// (`"resend:ip:…"`, `"resend:account:minute:…"`), so two limits never share
/// one. A key is always used with the same `limit`.
///
/// Asynchronous and with a `Fault`, so that a shared store (D31, trigger:
/// more than one instance) fits behind it; the in-memory one never fails.
pub trait RateLimiter: Send + Sync {
    fn attempt<'a>(
        &'a self,
        key: &'a str,
        limit: RateLimit,
    ) -> BoxFuture<'a, Result<RateDecision, Fault>>;
}

/// Above this many keys, an attempt first drops the windows that ended.
const PRUNE_THRESHOLD: usize = 1024;

/// Fixed windows in memory, per instance (D31). A window starts with the
/// first attempt of its key and lasts `limit.window()`; up to `limit.max()`
/// attempts fit in it. At its end, the next attempt starts a new one. Across
/// the boundary between two windows up to twice the limit may pass: accepted
/// in D31.
pub struct InMemoryRateLimiterAdapter {
    clock: Arc<dyn Clock>,
    state: Mutex<State>,
}

struct State {
    windows: HashMap<String, Window>,
    /// How many keys trigger the next pruning: doubles with what survives,
    /// so pruning stays amortized when most windows are alive.
    prune_at: usize,
}

#[derive(Clone, Copy)]
struct Window {
    start: SystemTime,
    length: Duration,
    attempts: u32,
}

impl Window {
    /// How long until it ends, or `None` if it already did. A clock that
    /// went back counts as no time elapsed: the window does not end early.
    fn remaining(&self, now: SystemTime) -> Option<Duration> {
        let elapsed = now.duration_since(self.start).unwrap_or(Duration::ZERO);
        self.length
            .checked_sub(elapsed)
            .filter(|remaining| !remaining.is_zero())
    }
}

impl InMemoryRateLimiterAdapter {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        Self {
            clock,
            state: Mutex::new(State {
                windows: HashMap::new(),
                prune_at: PRUNE_THRESHOLD,
            }),
        }
    }

    fn decide(&self, key: &str, limit: RateLimit) -> RateDecision {
        let now = self.clock.now();
        let mut state = self.state.lock().expect("invariante: mutex sin envenenar");

        if state.windows.len() > state.prune_at {
            state
                .windows
                .retain(|_, window| window.remaining(now).is_some());
            state.prune_at = PRUNE_THRESHOLD.max(state.windows.len() * 2);
        }

        if let Some(window) = state.windows.get_mut(key)
            && let Some(remaining) = window.remaining(now)
        {
            if window.attempts >= limit.max.get() {
                return RateDecision::Limited {
                    retry_after: remaining,
                };
            }
            window.attempts += 1;
            return RateDecision::Allowed;
        }

        state.windows.insert(
            key.to_owned(),
            Window {
                start: now,
                length: limit.window,
                attempts: 1,
            },
        );
        RateDecision::Allowed
    }
}

impl RateLimiter for InMemoryRateLimiterAdapter {
    fn attempt<'a>(
        &'a self,
        key: &'a str,
        limit: RateLimit,
    ) -> BoxFuture<'a, Result<RateDecision, Fault>> {
        Box::pin(ready(Ok(self.decide(key, limit))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        pin::pin,
        task::{Context, Poll, Waker},
    };

    /// A clock that only moves when the test says (TDD-2: `Fake`, state).
    struct FakeClockAdapter(Mutex<SystemTime>);

    impl FakeClockAdapter {
        fn new() -> Arc<Self> {
            Arc::new(Self(Mutex::new(
                SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
            )))
        }

        fn advance(&self, by: Duration) {
            *self.0.lock().expect("invariante: mutex sin envenenar") += by;
        }

        fn rewind(&self, by: Duration) {
            *self.0.lock().expect("invariante: mutex sin envenenar") -= by;
        }
    }

    impl Clock for FakeClockAdapter {
        fn now(&self) -> SystemTime {
            *self.0.lock().expect("invariante: mutex sin envenenar")
        }
    }

    /// The in-memory limiter answers at once: no runtime needed.
    fn now_or_never<F: Future>(future: F) -> F::Output {
        match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("invariante: el limitador en memoria responde de inmediato"),
        }
    }

    crate::rate_limiter_contract! {
        new_limiter: InMemoryRateLimiterAdapter::new(FakeClockAdapter::new()),
        run: now_or_never,
    }

    const MINUTE: Duration = Duration::from_secs(60);

    fn limit(max: u32) -> RateLimit {
        RateLimit::per_minute(NonZeroU32::new(max).expect("invariante: límite de prueba > 0"))
    }

    fn attempt(limiter: &InMemoryRateLimiterAdapter, key: &str, max: u32) -> RateDecision {
        now_or_never(limiter.attempt(key, limit(max))).expect("el limitador en memoria no falla")
    }

    fn limiter() -> (InMemoryRateLimiterAdapter, Arc<FakeClockAdapter>) {
        let clock = FakeClockAdapter::new();
        (InMemoryRateLimiterAdapter::new(clock.clone()), clock)
    }

    #[test]
    fn allows_up_to_the_limit_within_a_window() {
        let (limiter, _clock) = limiter();

        let decisions: Vec<RateDecision> = (0..3).map(|_| attempt(&limiter, "k", 3)).collect();

        assert_eq!(decisions, vec![RateDecision::Allowed; 3]);
    }

    #[test]
    fn limits_the_attempt_over_the_limit_until_the_window_ends() {
        let (limiter, clock) = limiter();
        attempt(&limiter, "k", 2);
        clock.advance(Duration::from_secs(20));
        attempt(&limiter, "k", 2);

        let decision = attempt(&limiter, "k", 2);

        assert_eq!(
            decision,
            RateDecision::Limited {
                retry_after: Duration::from_secs(40)
            }
        );
    }

    /// A limited attempt is not recorded: it neither extends the window nor
    /// counts in the next one.
    #[test]
    fn a_limited_attempt_is_not_recorded() {
        let (limiter, clock) = limiter();
        attempt(&limiter, "k", 1);
        clock.advance(Duration::from_secs(59));
        attempt(&limiter, "k", 1);

        clock.advance(Duration::from_secs(1));

        assert_eq!(attempt(&limiter, "k", 1), RateDecision::Allowed);
    }

    /// The boundary: the last instant of a window still belongs to it; the
    /// window ends exactly `window` after its first attempt.
    #[test]
    fn the_window_ends_exactly_one_window_after_its_first_attempt() {
        let (limiter, clock) = limiter();
        attempt(&limiter, "k", 1);

        clock.advance(MINUTE - Duration::from_millis(1));
        assert_eq!(
            attempt(&limiter, "k", 1),
            RateDecision::Limited {
                retry_after: Duration::from_millis(1)
            }
        );

        clock.advance(Duration::from_millis(1));
        assert_eq!(attempt(&limiter, "k", 1), RateDecision::Allowed);
    }

    /// D31 accepts it: at the end of one window and at the start of the next,
    /// up to twice the limit passes. The new window then fills up again.
    #[test]
    fn across_the_boundary_up_to_twice_the_limit_passes() {
        let (limiter, clock) = limiter();
        attempt(&limiter, "k", 2);
        clock.advance(MINUTE - Duration::from_secs(1));
        assert_eq!(attempt(&limiter, "k", 2), RateDecision::Allowed);

        clock.advance(Duration::from_secs(1));
        let next_window: Vec<RateDecision> = (0..3).map(|_| attempt(&limiter, "k", 2)).collect();

        assert_eq!(
            next_window,
            vec![
                RateDecision::Allowed,
                RateDecision::Allowed,
                RateDecision::Limited {
                    retry_after: MINUTE
                },
            ]
        );
    }

    #[test]
    fn each_key_has_its_own_window() {
        let (limiter, _clock) = limiter();
        attempt(&limiter, "a", 1);

        assert_eq!(attempt(&limiter, "b", 1), RateDecision::Allowed);
        assert!(matches!(
            attempt(&limiter, "a", 1),
            RateDecision::Limited { .. }
        ));
    }

    /// If the system clock goes back, the window does not end early: the
    /// time elapsed counts as zero.
    #[test]
    fn a_clock_that_goes_back_keeps_the_window() {
        let (limiter, clock) = limiter();
        attempt(&limiter, "k", 1);

        clock.rewind(Duration::from_secs(30));

        assert_eq!(
            attempt(&limiter, "k", 1),
            RateDecision::Limited {
                retry_after: MINUTE
            }
        );
    }

    /// Windows that ended are dropped, so the memory does not grow with
    /// every key ever seen.
    #[test]
    fn ended_windows_are_dropped() {
        let (limiter, clock) = limiter();
        for n in 0..(PRUNE_THRESHOLD + 1) {
            attempt(&limiter, &format!("old-{n}"), 1);
        }

        clock.advance(MINUTE);
        attempt(&limiter, "new", 1);

        let kept = limiter
            .state
            .lock()
            .expect("invariante: mutex sin envenenar")
            .windows
            .len();
        assert_eq!(kept, 1);
    }
}
