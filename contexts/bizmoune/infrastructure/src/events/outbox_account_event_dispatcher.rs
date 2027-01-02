use bizmoune_application::ports::{
    inbound::account_event_subscriber::AccountEventSubscriber,
    outbound::{
        account_outbox_repository::AccountOutboxRepository,
        dtos::account_outbox_payloads::AccountOutboxEntry,
    },
};
use kernel::{Clock, Fault, FaultReporter};
use std::{sync::Arc, time::Duration};
use tokio::sync::watch;

/// How many events one pass takes at most.
pub const BATCH: usize = 10;
/// How long the subscribers have for one event: past it, the event counts as
/// failed and is scheduled again. It bounds a pass, so that `LEASE` covers it.
pub const EVENT_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a taken event stays taken (D48): if the process dies before
/// answering, another pass takes it again after that. At least once. It
/// covers a whole pass (`BATCH` events of `EVENT_TIMEOUT` each, with room
/// for the outbox), so no other dispatcher takes an event of a pass still
/// in course.
pub const LEASE: Duration = Duration::from_secs(6 * 60);
/// How long the loop waits when there was nothing to do.
pub const POLL: Duration = Duration::from_secs(1);
/// The first wait after a failed delivery; it doubles with each failure.
pub const FIRST_RETRY: Duration = Duration::from_secs(1);
/// The longest wait between two attempts.
pub const MAX_RETRY: Duration = Duration::from_secs(300);

/// How long to wait after the `attempts`-th failure: `FIRST_RETRY`, doubled
/// with each failure, and never more than `MAX_RETRY`.
pub fn retry_delay(attempts: u32) -> Duration {
    let doublings = attempts.saturating_sub(1).min(31);
    FIRST_RETRY
        .checked_mul(1 << doublings)
        .map_or(MAX_RETRY, |delay| delay.min(MAX_RETRY))
}

/// What one pass did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dispatched {
    /// Events taken from the outbox.
    pub claimed: usize,
    /// Of those, the ones every subscriber took: processed.
    pub delivered: usize,
    /// Of those, the ones a subscriber failed: scheduled again.
    pub failed: usize,
}

/// The dispatcher of the outbox of `Account` (D48): it takes the events that
/// are due, hands each to every subscriber in order, and marks it processed
/// once all of them took it. An event a subscriber fails is scheduled again,
/// with a wait that grows with each failure, and the subscribers that took
/// it get it again too: each reaction is at least once, so it has to
/// tolerate a repetition. The same process never delivers a processed event
/// again.
///
/// It is the dispatcher of the harness (HEX-7: infrastructure, never
/// `application`), reading the outbox instead of a publisher port: the
/// repository writes the events with the account (the deviation accepted in
/// D48). `apps/oasis` runs its loop (`run`) next to the server and stops it
/// with the orderly shutdown.
///
/// It is the global handler of tree B for the events (ERR-4.7): the `Fault`
/// of a subscriber or of the outbox goes to the `FaultReporter`, and the
/// loop goes on.
pub struct OutboxAccountEventDispatcher {
    outbox: Arc<dyn AccountOutboxRepository>,
    subscribers: Vec<Arc<dyn AccountEventSubscriber>>,
    clock: Arc<dyn Clock>,
    faults: Arc<dyn FaultReporter>,
}

impl OutboxAccountEventDispatcher {
    pub fn new(
        outbox: Arc<dyn AccountOutboxRepository>,
        subscribers: Vec<Arc<dyn AccountEventSubscriber>>,
        clock: Arc<dyn Clock>,
        faults: Arc<dyn FaultReporter>,
    ) -> Self {
        Self {
            outbox,
            subscribers,
            clock,
            faults,
        }
    }

    /// One pass over the events due now. Fails with the `Fault` of the outbox
    /// (to take, mark or schedule); the `Fault` of a subscriber is reported
    /// and the event scheduled again. Runs on tokio with its timers: each
    /// event has `EVENT_TIMEOUT`.
    pub async fn dispatch_due(&self) -> Result<Dispatched, Fault> {
        self.dispatch(|| false).await
    }

    /// Like `dispatch_due`, but it stops between two events once `stopping`
    /// says so: the event in course ends, and the ones taken and not handed
    /// come back after their lease.
    async fn dispatch(&self, stopping: impl Fn() -> bool) -> Result<Dispatched, Fault> {
        let now = self.clock.now();
        let entries = self.outbox.claim_due(now, now + LEASE, BATCH).await?;
        let mut dispatched = Dispatched {
            claimed: entries.len(),
            ..Dispatched::default()
        };
        for entry in entries {
            if stopping() {
                break;
            }
            let handed = tokio::time::timeout(EVENT_TIMEOUT, self.hand(&entry))
                .await
                .unwrap_or_else(|_| {
                    Err(Fault::new(
                        "outbox: the subscribers took longer than the event timeout",
                    ))
                });
            match handed {
                Ok(()) => {
                    self.outbox.mark_processed(entry.id).await?;
                    dispatched.delivered += 1;
                }
                Err(fault) => {
                    self.faults.report(&fault);
                    let attempts = entry.attempts.saturating_add(1);
                    let retry_at = self.clock.now() + retry_delay(attempts);
                    self.outbox
                        .schedule_retry(entry.id, attempts, retry_at)
                        .await?;
                    dispatched.failed += 1;
                }
            }
        }
        Ok(dispatched)
    }

    /// To every subscriber, in order; the first failure stops it.
    async fn hand(&self, entry: &AccountOutboxEntry) -> Result<(), Fault> {
        for subscriber in &self.subscribers {
            subscriber.on(&entry.event).await?;
        }
        Ok(())
    }

    /// Dispatches until `stop` says `true` (or its sender is gone): a full
    /// batch goes on at once, anything else waits `POLL`. It checks `stop`
    /// between two events, so the stop waits for the event in course, and
    /// never for a wait.
    pub async fn run(&self, mut stop: watch::Receiver<bool>) {
        loop {
            if *stop.borrow() {
                return;
            }
            let full = match self.dispatch(|| *stop.borrow()).await {
                Ok(dispatched) => dispatched.claimed == BATCH,
                Err(fault) => {
                    self.faults.report(&fault);
                    false
                }
            };
            if full {
                continue;
            }
            tokio::select! {
                _ = tokio::time::sleep(POLL) => {}
                changed = stop.changed() => {
                    if changed.is_err() {
                        return;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistence::in_memory::in_memory_account::InMemoryAccountAdapter;
    use bizmoune_application::{
        ports::outbound::account_repository::AccountRepository,
        testing::{
            AccountOperation, FakeAccountAdapter, FakeAccountOutboxAdapter, FakeClockAdapter,
            SpyFaultReporterAdapter,
        },
    };
    use bizmoune_domain::{
        events::AccountEvent,
        model::account::{
            Account, account_factory::AccountFactory, account_id::AccountId,
            code_digest::CodeDigest, hashed_password::HashedPassword, sealed_code::SealedCode,
        },
    };
    use kernel::BoxFuture;
    use std::{sync::Mutex, time::SystemTime};

    /// Doble de `AccountEventSubscriber` (TDD-2: prefijo y nombre completo del
    /// puerto entrante): registra cada evento que recibe, en orden, también los
    /// de los intentos que falló. `set_failing` lo apaga y lo vuelve a encender
    /// mientras el despachador lo usa: un servidor de correo que se cae y vuelve.
    #[derive(Default)]
    struct SpyAccountEventSubscriber {
        failing: std::sync::atomic::AtomicBool,
        /// `on` never answers: a mail server that hangs.
        hanging: bool,
        received: Mutex<Vec<AccountEvent>>,
    }

    impl SpyAccountEventSubscriber {
        pub fn new() -> Self {
            Self::default()
        }

        /// Simula una falla técnica no declarada (árbol B) en cada `on`.
        pub fn failing() -> Self {
            let spy = Self::default();
            spy.set_failing(true);
            spy
        }

        /// Each `on` records the event and never answers.
        pub fn hanging() -> Self {
            Self {
                hanging: true,
                ..Self::default()
            }
        }

        pub fn set_failing(&self, failing: bool) {
            self.failing
                .store(failing, std::sync::atomic::Ordering::SeqCst);
        }

        /// Los eventos de cada `on`, en orden.
        pub fn received(&self) -> Vec<AccountEvent> {
            self.received
                .lock()
                .expect("invariante: mutex sin envenenar")
                .clone()
        }
    }

    impl AccountEventSubscriber for SpyAccountEventSubscriber {
        fn on<'a>(&'a self, event: &'a AccountEvent) -> BoxFuture<'a, Result<(), Fault>> {
            Box::pin(async move {
                self.received
                    .lock()
                    .expect("invariante: mutex sin envenenar")
                    .push(event.clone());
                if self.hanging {
                    std::future::pending::<()>().await;
                }
                if self.failing.load(std::sync::atomic::Ordering::SeqCst) {
                    return Err(Fault::new("spy account event subscriber outage"));
                }
                Ok(())
            })
        }
    }

    const HASH: &str =
        "$2b$12$12345678901234567890123456789012345673434534534534346346346346346890123456789012";

    fn start() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }

    fn created(username: &str) -> Account {
        Account::create(
            AccountId::new(format!("id-{username}")),
            AccountFactory::draft(
                username.into(),
                format!("{username}@example.com"),
                "password123",
            )
            .expect("a valid draft"),
            HashedPassword::new(HASH.into()).expect("a valid hash"),
            CodeDigest::new([7; CodeDigest::LEN]),
            SealedCode::new(format!("sealed-for-{username}").into_bytes()),
            start(),
        )
    }

    struct Setup {
        accounts: InMemoryAccountAdapter,
        clock: Arc<FakeClockAdapter>,
        faults: Arc<SpyFaultReporterAdapter>,
        dispatcher: OutboxAccountEventDispatcher,
    }

    fn setup(subscribers: Vec<Arc<SpyAccountEventSubscriber>>) -> Setup {
        let accounts = InMemoryAccountAdapter::new();
        let clock = Arc::new(FakeClockAdapter::at(start()));
        let faults = Arc::new(SpyFaultReporterAdapter::new());
        let dispatcher = OutboxAccountEventDispatcher::new(
            Arc::new(accounts.outbox()),
            subscribers
                .into_iter()
                .map(|s| s as Arc<dyn AccountEventSubscriber>)
                .collect(),
            clock.clone(),
            faults.clone(),
        );
        Setup {
            accounts,
            clock,
            faults,
            dispatcher,
        }
    }

    async fn register(setup: &Setup, username: &str) -> AccountEvent {
        let account = created(username);
        setup.accounts.insert(&account).await.expect("inserts");
        account.pending_events()[0].clone()
    }

    #[test]
    fn the_retry_delay_doubles_and_stops_at_five_minutes() {
        let delays: Vec<u64> = [1, 2, 3, 4, 9, 10, 40, u32::MAX]
            .map(|attempts| retry_delay(attempts).as_secs())
            .to_vec();

        assert_eq!(delays, [1, 2, 4, 8, 256, 300, 300, 300]);
    }

    /// D48: the lease of an event outlasts the longest pass, so no other
    /// dispatcher takes an event of a pass still in course.
    #[test]
    fn the_lease_covers_a_whole_pass_at_the_event_timeout() {
        let longest_pass = EVENT_TIMEOUT * u32::try_from(BATCH).expect("a small batch");

        assert!(LEASE > longest_pass, "{LEASE:?} <= {longest_pass:?}");
    }

    /// A subscriber that hangs does not hold the pass: past `EVENT_TIMEOUT`
    /// the event counts as failed, is reported and comes back in its retry.
    #[tokio::test(start_paused = true)]
    async fn a_subscriber_that_hangs_fails_the_event_after_its_timeout() {
        let hanging = Arc::new(SpyAccountEventSubscriber::hanging());
        let setup = setup(vec![hanging.clone()]);
        register(&setup, "ana").await;

        let started = tokio::time::Instant::now();
        let dispatched = setup.dispatcher.dispatch_due().await.expect("dispatches");
        let waited = started.elapsed();
        setup.clock.advance(retry_delay(1));
        let retried = setup.dispatcher.dispatch_due().await.expect("dispatches");

        assert_eq!((dispatched.claimed, dispatched.failed), (1, 1));
        assert_eq!(waited, EVENT_TIMEOUT);
        assert_eq!(setup.faults.reported().len(), 2);
        assert_eq!(retried.claimed, 1);
        assert_eq!(hanging.received().len(), 2);
    }

    /// The dispatcher over a `FakeAccountAdapter` whose outbox fails on
    /// `operation`, with one event of "ana" due.
    async fn failing_outbox_on(
        operation: AccountOperation,
        subscriber: Arc<SpyAccountEventSubscriber>,
    ) -> (FakeAccountAdapter, OutboxAccountEventDispatcher) {
        let accounts = FakeAccountAdapter::empty().failing_on(operation);
        accounts.insert(&created("ana")).await.expect("inserts");
        let dispatcher = OutboxAccountEventDispatcher::new(
            Arc::new(accounts.outbox_adapter()),
            vec![subscriber],
            Arc::new(FakeClockAdapter::at(start())),
            Arc::new(SpyFaultReporterAdapter::new()),
        );
        (accounts, dispatcher)
    }

    /// A `Fault` marking a delivered event is the pass's, and the event stays
    /// pending: it comes back after its lease (at least once).
    #[tokio::test]
    async fn a_fault_marking_an_event_is_returned_and_the_event_stays_pending() {
        let subscriber = Arc::new(SpyAccountEventSubscriber::new());
        let (accounts, dispatcher) =
            failing_outbox_on(AccountOperation::MarkProcessed, subscriber.clone()).await;

        let result = dispatcher.dispatch_due().await;

        assert!(result.is_err(), "{result:?}");
        assert_eq!(subscriber.received().len(), 1);
        assert_eq!(accounts.outbox().len(), 1);
        let pending = accounts
            .outbox_adapter()
            .claim_due(start() + LEASE, start() + LEASE + LEASE, BATCH)
            .await
            .expect("claims");
        assert_eq!(pending.len(), 1);
    }

    /// A `Fault` scheduling a failed event again is the pass's, and the event
    /// stays pending: it comes back after its lease.
    #[tokio::test]
    async fn a_fault_scheduling_a_retry_is_returned_and_the_event_stays_pending() {
        let subscriber = Arc::new(SpyAccountEventSubscriber::failing());
        let (accounts, dispatcher) =
            failing_outbox_on(AccountOperation::ScheduleRetry, subscriber).await;

        let result = dispatcher.dispatch_due().await;

        assert!(result.is_err(), "{result:?}");
        let pending = accounts
            .outbox_adapter()
            .claim_due(start() + LEASE, start() + LEASE + LEASE, BATCH)
            .await
            .expect("claims");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].attempts, 0);
    }

    /// D48: every subscriber gets the event, once, and a processed event is
    /// never delivered again by the same process, even after its lease.
    #[tokio::test]
    async fn a_processed_event_is_not_delivered_twice() {
        let first = Arc::new(SpyAccountEventSubscriber::new());
        let second = Arc::new(SpyAccountEventSubscriber::new());
        let setup = setup(vec![first.clone(), second.clone()]);
        let event = register(&setup, "ana").await;

        let once = setup.dispatcher.dispatch_due().await.expect("dispatches");
        setup.clock.advance(LEASE + Duration::from_secs(3600));
        let again = setup.dispatcher.dispatch_due().await.expect("dispatches");

        assert_eq!(
            once,
            Dispatched {
                claimed: 1,
                delivered: 1,
                failed: 0
            }
        );
        assert_eq!(again, Dispatched::default());
        assert_eq!(first.received(), std::slice::from_ref(&event));
        assert_eq!(second.received(), [event]);
        assert!(setup.faults.reported().is_empty());
    }

    /// D48: an event a subscriber fails is retried, not before its wait,
    /// with a wait that grows, and delivered once the subscriber is back.
    #[tokio::test]
    async fn an_event_that_fails_is_retried_until_it_is_delivered() {
        let subscriber = Arc::new(SpyAccountEventSubscriber::failing());
        let setup = setup(vec![subscriber.clone()]);
        let event = register(&setup, "ana").await;

        let first = setup.dispatcher.dispatch_due().await.expect("dispatches");
        setup.clock.advance(Duration::from_millis(999));
        let too_soon = setup.dispatcher.dispatch_due().await.expect("dispatches");
        setup.clock.advance(Duration::from_millis(1));
        let second = setup.dispatcher.dispatch_due().await.expect("dispatches");
        setup.clock.advance(Duration::from_millis(1_999));
        let too_soon_again = setup.dispatcher.dispatch_due().await.expect("dispatches");
        subscriber.set_failing(false);
        setup.clock.advance(Duration::from_millis(1));
        let third = setup.dispatcher.dispatch_due().await.expect("dispatches");
        setup.clock.advance(Duration::from_secs(3600));
        let after = setup.dispatcher.dispatch_due().await.expect("dispatches");

        assert_eq!(first.failed, 1);
        assert_eq!(too_soon, Dispatched::default());
        assert_eq!(second.failed, 1);
        assert_eq!(too_soon_again, Dispatched::default());
        assert_eq!(third.delivered, 1);
        assert_eq!(after, Dispatched::default());
        assert_eq!(subscriber.received(), [event.clone(), event.clone(), event]);
        assert_eq!(
            setup.faults.reported(),
            ["spy account event subscriber outage"; 2]
        );
    }

    /// An event that fails does not hold the others back.
    #[tokio::test]
    async fn an_event_that_fails_does_not_stop_the_next_one() {
        let failing = Arc::new(SpyAccountEventSubscriber::failing());
        let setup = setup(vec![failing.clone()]);
        register(&setup, "ana").await;
        register(&setup, "bea").await;

        let dispatched = setup.dispatcher.dispatch_due().await.expect("dispatches");

        assert_eq!(dispatched.claimed, 2);
        assert_eq!(dispatched.failed, 2);
        assert_eq!(failing.received().len(), 2);
    }

    /// The subscribers after the one that fails do not get the event until
    /// it is retried: the first failure stops it.
    #[tokio::test]
    async fn the_first_failing_subscriber_stops_the_event() {
        let failing = Arc::new(SpyAccountEventSubscriber::failing());
        let after = Arc::new(SpyAccountEventSubscriber::new());
        let setup = setup(vec![failing, after.clone()]);
        register(&setup, "ana").await;

        setup.dispatcher.dispatch_due().await.expect("dispatches");

        assert!(after.received().is_empty());
    }

    /// A `Fault` of the outbox is the pass's: nothing is delivered.
    #[tokio::test]
    async fn a_fault_of_the_outbox_is_returned() {
        let subscriber = Arc::new(SpyAccountEventSubscriber::new());
        let dispatcher = OutboxAccountEventDispatcher::new(
            Arc::new(FakeAccountOutboxAdapter::failing()),
            vec![subscriber.clone()],
            Arc::new(FakeClockAdapter::at(start())),
            Arc::new(SpyFaultReporterAdapter::new()),
        );

        let result = dispatcher.dispatch_due().await;

        assert!(result.is_err(), "{result:?}");
        assert!(subscriber.received().is_empty());
    }

    /// The loop dispatches what is due, goes on after a `Fault` of the
    /// outbox (reporting it), and returns once asked to stop.
    #[tokio::test]
    async fn run_dispatches_and_stops_when_asked() {
        let subscriber = Arc::new(SpyAccountEventSubscriber::new());
        let setup = setup(vec![subscriber.clone()]);
        let event = register(&setup, "ana").await;
        let (stop, stopped) = watch::channel(false);
        let dispatcher = Arc::new(setup.dispatcher);

        let running = tokio::spawn({
            let dispatcher = dispatcher.clone();
            async move { dispatcher.run(stopped).await }
        });
        for _ in 0..100 {
            if !subscriber.received().is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        stop.send(true).expect("the loop listens");

        tokio::time::timeout(Duration::from_secs(5), running)
            .await
            .expect("stops in time, without waiting its poll")
            .expect("does not panic");
        assert_eq!(subscriber.received(), [event]);
    }

    #[tokio::test]
    async fn run_reports_a_fault_of_the_outbox_and_goes_on() {
        let faults = Arc::new(SpyFaultReporterAdapter::new());
        let dispatcher = OutboxAccountEventDispatcher::new(
            Arc::new(FakeAccountAdapter::failing().outbox_adapter()),
            Vec::new(),
            Arc::new(FakeClockAdapter::at(start())),
            faults.clone(),
        );
        let (stop, stopped) = watch::channel(false);
        let dispatcher = Arc::new(dispatcher);

        let running = tokio::spawn({
            let dispatcher = dispatcher.clone();
            async move { dispatcher.run(stopped).await }
        });
        // Two reports: it went on after the first one.
        tokio::time::pause();
        for _ in 0..100 {
            if faults.reported().len() >= 2 {
                break;
            }
            tokio::time::sleep(POLL).await;
        }
        stop.send(true).expect("the loop listens");

        tokio::time::timeout(Duration::from_secs(5), running)
            .await
            .expect("stops in time")
            .expect("does not panic");
        assert!(faults.reported().len() >= 2, "{:?}", faults.reported());
        assert_eq!(faults.reported()[0], "fake repository outage");
    }

    /// Asked to stop in the middle of a pass, it ends the event in course
    /// and leaves the rest for after their lease.
    #[tokio::test]
    async fn a_stop_ends_the_event_in_course_and_leaves_the_rest() {
        let subscriber = Arc::new(SpyAccountEventSubscriber::new());
        let setup = setup(vec![subscriber.clone()]);
        register(&setup, "ana").await;
        register(&setup, "bea").await;
        let handed = std::sync::atomic::AtomicUsize::new(0);

        let dispatched = setup
            .dispatcher
            .dispatch(|| handed.fetch_add(1, std::sync::atomic::Ordering::SeqCst) >= 1)
            .await
            .expect("dispatches");
        setup.clock.advance(LEASE);
        let rest = setup.dispatcher.dispatch_due().await.expect("dispatches");

        assert_eq!(dispatched.claimed, 2);
        assert_eq!(dispatched.delivered, 1);
        assert_eq!(rest.delivered, 1);
        assert_eq!(subscriber.received().len(), 2);
    }
}
