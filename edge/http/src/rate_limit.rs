//! Rate limits (D31): how many attempts a key may make per window.
//!
//! Applied in the HTTP adapters (the `api` of each context), never in the
//! handlers: a limit protects the transport, not a business rule.

use kernel::{BoxFuture, Clock, Fault};
use std::{
    collections::HashMap,
    future::ready,
    num::{NonZeroU32, NonZeroUsize},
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
/// more than one instance) fits behind it. The in-memory one fails when its
/// map is full (see `InMemoryRateLimiterAdapter`).
pub trait RateLimiter: Send + Sync {
    fn attempt<'a>(
        &'a self,
        key: &'a str,
        limit: RateLimit,
    ) -> BoxFuture<'a, Result<RateDecision, Fault>>;
}

/// How often, in the time of the clock, an attempt first drops the windows
/// that ended. A sweep goes through the whole map, so it is not done on
/// every attempt; an ended window waits at most this long to leave.
const SWEEP_INTERVAL: Duration = Duration::from_secs(1);

/// Fixed windows in memory, per instance (D31). A window starts with the
/// first attempt of its key and lasts `limit.window()`; up to `limit.max()`
/// attempts fit in it. At its end, the next attempt starts a new one. Across
/// the boundary between two windows up to twice the limit may pass: accepted
/// in D31.
///
/// The windows that ended are dropped by a periodic sweep (`SWEEP_INTERVAL`),
/// and the map holds at most `max_entries` keys. At the cap, a new key fails
/// closed: a `Fault`, like a limiter that cannot answer, never a request
/// without its limit. The keys already in the map still answer.
pub struct InMemoryRateLimiterAdapter {
    clock: Arc<dyn Clock>,
    max_entries: NonZeroUsize,
    state: Mutex<State>,
}

struct State {
    windows: HashMap<String, Window>,
    /// When the last sweep ran; `None` before the first attempt.
    last_sweep: Option<SystemTime>,
}

impl State {
    /// Drops the windows that ended, if `SWEEP_INTERVAL` passed since the
    /// last sweep. A clock that went back counts as no time elapsed.
    fn sweep(&mut self, now: SystemTime) {
        let due = self.last_sweep.is_none_or(|last| {
            now.duration_since(last).unwrap_or(Duration::ZERO) >= SWEEP_INTERVAL
        });
        if due {
            self.windows
                .retain(|_, window| window.remaining(now).is_some());
            self.last_sweep = Some(now);
        }
    }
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
    /// At most `max_entries` keys in memory (`RATE_LIMIT_MAX_ENTRIES`).
    pub fn new(clock: Arc<dyn Clock>, max_entries: NonZeroUsize) -> Self {
        Self {
            clock,
            max_entries,
            state: Mutex::new(State {
                windows: HashMap::new(),
                last_sweep: None,
            }),
        }
    }

    fn decide(&self, key: &str, limit: RateLimit) -> Result<RateDecision, Fault> {
        let now = self.clock.now();
        let mut state = self.state.lock().expect("invariante: mutex sin envenenar");
        state.sweep(now);

        if let Some(window) = state.windows.get_mut(key)
            && let Some(remaining) = window.remaining(now)
        {
            if window.attempts >= limit.max.get() {
                return Ok(RateDecision::Limited {
                    retry_after: remaining,
                });
            }
            window.attempts += 1;
            return Ok(RateDecision::Allowed);
        }

        // A key still in the map (its window ended, not yet swept) is
        // replaced and does not grow it; only a new key hits the cap.
        if !state.windows.contains_key(key) && state.windows.len() >= self.max_entries.get() {
            return Err(Fault::new(format!(
                "rate limiter: {} entradas, el tope de RATE_LIMIT_MAX_ENTRIES",
                self.max_entries
            )));
        }

        state.windows.insert(
            key.to_owned(),
            Window {
                start: now,
                length: limit.window,
                attempts: 1,
            },
        );
        Ok(RateDecision::Allowed)
    }
}

impl RateLimiter for InMemoryRateLimiterAdapter {
    fn attempt<'a>(
        &'a self,
        key: &'a str,
        limit: RateLimit,
    ) -> BoxFuture<'a, Result<RateDecision, Fault>> {
        Box::pin(ready(self.decide(key, limit)))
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
        new_limiter: InMemoryRateLimiterAdapter::new(FakeClockAdapter::new(), cap(100)),
        run: now_or_never,
    }

    const MINUTE: Duration = Duration::from_secs(60);

    fn limit(max: u32) -> RateLimit {
        RateLimit::per_minute(NonZeroU32::new(max).expect("invariante: límite de prueba > 0"))
    }

    fn attempt(limiter: &InMemoryRateLimiterAdapter, key: &str, max: u32) -> RateDecision {
        now_or_never(limiter.attempt(key, limit(max))).expect("el limitador en memoria no falla")
    }

    fn cap(n: usize) -> NonZeroUsize {
        NonZeroUsize::new(n).expect("invariante: tope de prueba > 0")
    }

    fn limiter() -> (InMemoryRateLimiterAdapter, Arc<FakeClockAdapter>) {
        limiter_capped(1000)
    }

    fn limiter_capped(max_entries: usize) -> (InMemoryRateLimiterAdapter, Arc<FakeClockAdapter>) {
        let clock = FakeClockAdapter::new();
        (
            InMemoryRateLimiterAdapter::new(clock.clone(), cap(max_entries)),
            clock,
        )
    }

    fn try_attempt(limiter: &InMemoryRateLimiterAdapter, key: &str) -> Result<RateDecision, Fault> {
        now_or_never(limiter.attempt(key, limit(1)))
    }

    fn kept_keys(limiter: &InMemoryRateLimiterAdapter) -> Vec<String> {
        let mut keys: Vec<String> = limiter
            .state
            .lock()
            .expect("invariante: mutex sin envenenar")
            .windows
            .keys()
            .cloned()
            .collect();
        keys.sort();
        keys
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

    /// A window that ended is dropped: the map does not keep it, even if
    /// its key never comes back.
    #[test]
    fn an_ended_window_is_not_kept() {
        let (limiter, clock) = limiter();
        attempt(&limiter, "old", 1);

        clock.advance(MINUTE);
        attempt(&limiter, "new", 1);

        assert_eq!(kept_keys(&limiter), vec!["new".to_string()]);
    }

    /// A window still running is kept.
    #[test]
    fn a_running_window_is_kept() {
        let (limiter, clock) = limiter();
        attempt(&limiter, "old", 1);

        clock.advance(MINUTE - Duration::from_secs(1));
        attempt(&limiter, "new", 1);

        assert_eq!(
            kept_keys(&limiter),
            vec!["new".to_string(), "old".to_string()]
        );
    }

    /// At the cap, a new key fails closed: the `Fault` of a limiter that
    /// cannot answer, which the endpoint turns into the 500 of `unexpected`.
    #[test]
    fn at_the_cap_a_new_key_answers_a_fault() {
        let (limiter, _clock) = limiter_capped(2);
        try_attempt(&limiter, "a").expect("room for a");
        try_attempt(&limiter, "b").expect("room for b");

        let result = try_attempt(&limiter, "c");

        assert!(result.is_err(), "{result:?}");
        assert_eq!(kept_keys(&limiter), vec!["a".to_string(), "b".to_string()]);
    }

    /// The cap does not stop the keys already in the map.
    #[test]
    fn at_the_cap_the_keys_in_the_map_still_answer() {
        let (limiter, _clock) = limiter_capped(2);
        try_attempt(&limiter, "a").expect("room for a");
        try_attempt(&limiter, "b").expect("room for b");

        let result = try_attempt(&limiter, "a");

        assert!(
            matches!(result, Ok(RateDecision::Limited { .. })),
            "{result:?}"
        );
    }

    /// Once their windows end, the entries leave room for new keys.
    #[test]
    fn at_the_cap_ended_windows_make_room() {
        let (limiter, clock) = limiter_capped(2);
        try_attempt(&limiter, "a").expect("room for a");
        try_attempt(&limiter, "b").expect("room for b");

        clock.advance(MINUTE);
        let result = try_attempt(&limiter, "c");

        assert_eq!(result.ok(), Some(RateDecision::Allowed));
        assert_eq!(kept_keys(&limiter), vec!["c".to_string()]);
    }
}
