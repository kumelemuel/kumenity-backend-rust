use bizmoune_application::ports::{
    inbound::account_event_subscriber::AccountEventSubscriber,
    outbound::{
        account_outbox_repository::AccountOutboxRepository,
        dtos::account_outbox_payloads::AccountOutboxEntry,
    },
};
use kernel::{Clock, Fault, FaultReporter};
use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};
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
/// The longest wait of the loop after a `Fault` of the outbox in a row (the
/// database is down): it starts at `POLL` and doubles up to here.
pub const MAX_FAULT_WAIT: Duration = Duration::from_secs(60);
/// How often the loop purges the processed events.
pub const PURGE_EVERY: Duration = Duration::from_secs(60 * 60);
/// How long a processed event stays in the outbox when nothing else is said
/// (`IDENTITY_OUTBOX_RETENTION_DAYS`): 7 days.
pub const DEFAULT_RETENTION: Duration = Duration::from_secs(7 * 24 * 60 * 60);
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

/// How long the loop waits after `faults` passes in a row that failed with a
/// `Fault` of the outbox: `POLL`, doubled with each one, and never more than
/// `MAX_FAULT_WAIT`.
pub fn fault_wait(faults: u32) -> Duration {
    let doublings = faults.saturating_sub(1).min(31);
    POLL.checked_mul(1 << doublings)
        .map_or(MAX_FAULT_WAIT, |wait| wait.min(MAX_FAULT_WAIT))
}

/// What one pass did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Dispatched {
    /// Events taken from the outbox, readable or not.
    pub claimed: usize,
    /// Of those, the ones every subscriber took: processed.
    pub delivered: usize,
    /// Of those, the ones a subscriber failed: scheduled again.
    pub failed: usize,
    /// Of those, the ones the outbox could not read: set aside.
    pub set_aside: usize,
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
/// An event the outbox cannot read (corrupt data) is set aside, with its
/// cause and without the data, and reported once: it does not hold the
/// others back. A person looks at it; the purge leaves it.
///
/// It is the global handler of tree B for the events (ERR-4.7): the `Fault`
/// of a subscriber or of the outbox goes to the `FaultReporter`, and the
/// loop goes on. After a `Fault` of the outbox it waits longer each time, up
/// to `MAX_FAULT_WAIT`, and back to `POLL` once a pass works.
///
/// Every `PURGE_EVERY` the loop deletes the events processed more than
/// `retention` ago.
pub struct OutboxAccountEventDispatcher {
    outbox: Arc<dyn AccountOutboxRepository>,
    subscribers: Vec<Arc<dyn AccountEventSubscriber>>,
    clock: Arc<dyn Clock>,
    faults: Arc<dyn FaultReporter>,
    retention: Duration,
}

impl OutboxAccountEventDispatcher {
    pub fn new(
        outbox: Arc<dyn AccountOutboxRepository>,
        subscribers: Vec<Arc<dyn AccountEventSubscriber>>,
        clock: Arc<dyn Clock>,
        faults: Arc<dyn FaultReporter>,
        retention: Duration,
    ) -> Self {
        Self {
            outbox,
            subscribers,
            clock,
            faults,
            retention,
        }
    }

    /// One pass over the events due now. Fails with the `Fault` of the outbox
    /// (to take, set aside, mark or schedule); the `Fault` of a subscriber is
    /// reported and the event scheduled again. An event the outbox cannot
    /// read is set aside after the readable ones are handed, and only then
    /// reported. Runs on tokio with its timers: each
    /// event has `EVENT_TIMEOUT`.
    pub async fn dispatch_due(&self) -> Result<Dispatched, Fault> {
        self.dispatch(|| false).await
    }

    /// Like `dispatch_due`, but it stops between two events once `stopping`
    /// says so: the event in course ends, and the ones taken and not handed
    /// come back after their lease.
    async fn dispatch(&self, stopping: impl Fn() -> bool) -> Result<Dispatched, Fault> {
        let now = self.clock.now();
        let claim = self.outbox.claim_due(now, now + LEASE, BATCH).await?;
        let mut dispatched = Dispatched {
            claimed: claim.len(),
            ..Dispatched::default()
        };
        for entry in claim.entries {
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
                    self.outbox
                        .mark_processed(entry.id, self.clock.now())
                        .await?;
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
        // After the readable ones: a `Fault` here does not hold them back.
        for unreadable in claim.unreadable {
            if stopping() {
                break;
            }
            self.outbox
                .set_aside(unreadable.id, &unreadable.cause, self.clock.now())
                .await?;
            self.faults.report(&Fault::new(format!(
                "outbox: event {} is unreadable and was set aside: {}",
                unreadable.id, unreadable.cause
            )));
            dispatched.set_aside += 1;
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

    /// Deletes the events processed more than `retention` ago, and answers
    /// how many.
    pub async fn purge(&self) -> Result<u64, Fault> {
        let before = self
            .clock
            .now()
            .checked_sub(self.retention)
            .unwrap_or(SystemTime::UNIX_EPOCH);
        self.outbox.purge_processed(before).await
    }

    /// Dispatches until `stop` says `true` (or its sender is gone): a full
    /// batch goes on at once, anything else waits `POLL`, and a `Fault` of
    /// the outbox waits `fault_wait` of the ones in a row. It purges when it
    /// starts and then every `PURGE_EVERY` on the clock; a `Fault` of the
    /// purge is reported and it tries again in `PURGE_EVERY`. It checks
    /// `stop` between two events, so the stop waits for the event in course,
    /// and never for a wait.
    pub async fn run(&self, mut stop: watch::Receiver<bool>) {
        let mut faults_in_a_row: u32 = 0;
        let mut next_purge = None;
        loop {
            if *stop.borrow() {
                return;
            }
            let now = self.clock.now();
            if next_purge.is_none_or(|at| now >= at) {
                if let Err(fault) = self.purge().await {
                    self.faults.report(&fault);
                }
                next_purge = Some(now + PURGE_EVERY);
            }
            let wait = match self.dispatch(|| *stop.borrow()).await {
                Ok(dispatched) => {
                    faults_in_a_row = 0;
                    if dispatched.claimed == BATCH {
                        continue;
                    }
                    POLL
                }
                Err(fault) => {
                    self.faults.report(&fault);
                    faults_in_a_row = faults_in_a_row.saturating_add(1);
                    fault_wait(faults_in_a_row)
                }
            };
            tokio::select! {
                _ = tokio::time::sleep(wait) => {}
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
            DEFAULT_RETENTION,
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
            DEFAULT_RETENTION,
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
            .expect("claims")
            .entries;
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
            .expect("claims")
            .entries;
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
                ..Dispatched::default()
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
            DEFAULT_RETENTION,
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
            DEFAULT_RETENTION,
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

    #[test]
    fn the_fault_wait_doubles_and_stops_at_a_minute() {
        let waits: Vec<u64> = [1, 2, 3, 6, 7, 8, u32::MAX]
            .map(|faults| fault_wait(faults).as_secs())
            .to_vec();

        assert_eq!(waits, [1, 2, 4, 32, 60, 60, 60]);
    }

    /// The dispatcher over `accounts` (a `FakeAccountAdapter`), with one
    /// spy subscriber, on a clock at `start()`.
    fn over_fake(
        accounts: &FakeAccountAdapter,
    ) -> (
        Arc<SpyAccountEventSubscriber>,
        Arc<SpyFaultReporterAdapter>,
        OutboxAccountEventDispatcher,
    ) {
        let subscriber = Arc::new(SpyAccountEventSubscriber::new());
        let faults = Arc::new(SpyFaultReporterAdapter::new());
        let dispatcher = OutboxAccountEventDispatcher::new(
            Arc::new(accounts.outbox_adapter()),
            vec![subscriber.clone()],
            Arc::new(FakeClockAdapter::at(start())),
            faults.clone(),
            DEFAULT_RETENTION,
        );
        (subscriber, faults, dispatcher)
    }

    const CORRUPT: &str = "dato corrupto: email de outbox inválido";

    /// An event the outbox cannot read does not stop the ones after it: it
    /// is set aside with its cause, reported once, and never taken again.
    #[tokio::test]
    async fn an_unreadable_event_is_set_aside_and_the_next_ones_are_delivered() {
        let accounts = FakeAccountAdapter::empty().with_unreadable_event(CORRUPT);
        let ana = created("ana");
        accounts.insert(&ana).await.expect("inserts");
        let (subscriber, faults, dispatcher) = over_fake(&accounts);

        let dispatched = dispatcher.dispatch_due().await.expect("dispatches");
        let later = OutboxAccountEventDispatcher::new(
            Arc::new(accounts.outbox_adapter()),
            vec![subscriber.clone()],
            Arc::new(FakeClockAdapter::at(start() + LEASE + LEASE)),
            faults.clone(),
            DEFAULT_RETENTION,
        )
        .dispatch_due()
        .await
        .expect("dispatches");

        assert_eq!(
            dispatched,
            Dispatched {
                claimed: 2,
                delivered: 1,
                set_aside: 1,
                ..Dispatched::default()
            }
        );
        assert_eq!(later, Dispatched::default());
        assert_eq!(subscriber.received(), ana.pending_events());
        assert_eq!(
            accounts.set_aside_events(),
            [(1, CORRUPT.to_string(), start())]
        );
        assert_eq!(
            faults.reported(),
            [format!(
                "outbox: event 1 is unreadable and was set aside: {CORRUPT}"
            )]
        );
    }

    /// A `Fault` setting an unreadable event aside is the pass's, and the
    /// event is not reported as unreadable: that happens once, when it is set
    /// aside. The readable events of the pass were handed before it.
    #[tokio::test]
    async fn a_fault_setting_aside_is_returned_after_the_readable_events() {
        let accounts = FakeAccountAdapter::empty()
            .failing_on(AccountOperation::SetAside)
            .with_unreadable_event(CORRUPT);
        let ana = created("ana");
        accounts.insert(&ana).await.expect("inserts");
        let (subscriber, faults, dispatcher) = over_fake(&accounts);

        let result = dispatcher.dispatch_due().await;

        assert!(result.is_err(), "{result:?}");
        assert!(faults.reported().is_empty(), "{:?}", faults.reported());
        assert!(accounts.set_aside_events().is_empty());
        assert_eq!(subscriber.received(), ana.pending_events());
        assert_eq!(accounts.processed_events(), 1);
    }

    /// Waits, on tokio's paused clock, until `subscriber` got `count` events,
    /// and answers how long it took, to the 100 ms.
    async fn until_received(subscriber: &SpyAccountEventSubscriber, count: usize) -> Duration {
        let started = tokio::time::Instant::now();
        while subscriber.received().len() < count {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        started.elapsed()
    }

    /// With the database down, the loop waits longer after each `Fault`, up
    /// to `MAX_FAULT_WAIT`, instead of one report a second; once the outbox
    /// answers, it goes back to `POLL`, and the next outage starts again
    /// from the first wait.
    #[tokio::test(start_paused = true)]
    async fn run_waits_longer_after_each_fault_and_goes_back_once_the_outbox_answers() {
        let accounts = FakeAccountAdapter::empty();
        accounts.fail_next_claims(10);
        accounts.insert(&created("ana")).await.expect("inserts");
        let (subscriber, faults, dispatcher) = over_fake(&accounts);
        let (stop, stopped) = watch::channel(false);
        let dispatcher = Arc::new(dispatcher);

        let running = tokio::spawn({
            let dispatcher = dispatcher.clone();
            async move { dispatcher.run(stopped).await }
        });
        let down = until_received(&subscriber, 1).await;
        accounts.insert(&created("bea")).await.expect("inserts");
        let back = until_received(&subscriber, 2).await;
        accounts.fail_next_claims(1);
        accounts.insert(&created("cai")).await.expect("inserts");
        let again = until_received(&subscriber, 3).await;
        stop.send(true).expect("the loop listens");
        running.await.expect("does not panic");

        // 1 + 2 + 4 + 8 + 16 + 32 + 60 + 60 + 60 + 60 seconds.
        let waited: Duration = (1..=10).map(fault_wait).sum();
        assert_eq!(waited, Duration::from_secs(303));
        assert!(
            down >= waited && down < waited + Duration::from_millis(200),
            "{down:?}"
        );
        assert!(back <= POLL + Duration::from_millis(100), "{back:?}");
        // At most a `POLL` until the next pass fails, then the first wait.
        let first_again = POLL + fault_wait(1) + Duration::from_millis(100);
        assert!(again <= first_again, "{again:?}");
        assert_eq!(faults.reported(), ["fake repository outage"; 11]);
    }

    /// The purge deletes the events processed more than `retention` ago, and
    /// only those.
    #[tokio::test]
    async fn the_purge_deletes_the_events_processed_more_than_the_retention_ago() {
        let setup = setup(vec![Arc::new(SpyAccountEventSubscriber::new())]);
        register(&setup, "ana").await;
        setup.dispatcher.dispatch_due().await.expect("dispatches");
        setup.clock.advance(Duration::from_secs(60));
        register(&setup, "bea").await;
        setup.dispatcher.dispatch_due().await.expect("dispatches");
        register(&setup, "cai").await;
        setup.clock.advance(DEFAULT_RETENTION);

        let purged = setup.dispatcher.purge().await.expect("purges");
        setup.clock.advance(Duration::from_secs(1));
        let then = setup.dispatcher.purge().await.expect("purges");

        // "ana", processed a minute before "bea", goes; "bea", processed
        // exactly the retention ago, goes a second later; "cai" is pending.
        assert_eq!((purged, then), (1, 1));
        let pending = setup
            .accounts
            .outbox()
            .claim_due(setup.clock.now(), setup.clock.now() + LEASE, BATCH)
            .await
            .expect("claims");
        assert_eq!(pending.len(), 1);
    }

    /// Waits, on tokio's paused clock, while the loop makes a few passes.
    async fn a_few_passes() {
        tokio::time::sleep(POLL * 3).await;
    }

    /// The loop purges when it starts, and again only once `PURGE_EVERY`
    /// went by on the clock, with the retention it was given.
    #[tokio::test(start_paused = true)]
    async fn run_purges_when_it_starts_and_then_every_purge_interval() {
        let retention = Duration::from_secs(60);
        let accounts = FakeAccountAdapter::empty();
        let subscriber = Arc::new(SpyAccountEventSubscriber::new());
        let clock = Arc::new(FakeClockAdapter::at(start()));
        let dispatcher = Arc::new(OutboxAccountEventDispatcher::new(
            Arc::new(accounts.outbox_adapter()),
            vec![subscriber.clone()],
            clock.clone(),
            Arc::new(SpyFaultReporterAdapter::new()),
            retention,
        ));
        accounts.insert(&created("ana")).await.expect("inserts");
        dispatcher.dispatch_due().await.expect("dispatches");
        clock.advance(retention * 2);
        accounts.insert(&created("bea")).await.expect("inserts");
        dispatcher.dispatch_due().await.expect("dispatches");
        let (stop, stopped) = watch::channel(false);

        let running = tokio::spawn({
            let dispatcher = dispatcher.clone();
            async move { dispatcher.run(stopped).await }
        });
        a_few_passes().await;
        // "ana" went when it started; "bea" was processed just now.
        let when_it_started = accounts.processed_events();
        clock.advance(PURGE_EVERY - Duration::from_secs(1));
        a_few_passes().await;
        // "bea" is old enough, but the next purge is not due yet.
        let before_the_interval = accounts.processed_events();
        clock.advance(Duration::from_secs(1));
        a_few_passes().await;
        let after_the_interval = accounts.processed_events();
        stop.send(true).expect("the loop listens");
        running.await.expect("does not panic");

        assert_eq!(
            (when_it_started, before_the_interval, after_the_interval),
            (1, 1, 0)
        );
    }

    /// A `Fault` of the purge is reported, and the loop goes on delivering.
    #[tokio::test(start_paused = true)]
    async fn run_reports_a_fault_of_the_purge_and_goes_on_delivering() {
        let accounts = FakeAccountAdapter::empty().failing_on(AccountOperation::PurgeProcessed);
        let (subscriber, faults, dispatcher) = over_fake(&accounts);
        let dispatcher = Arc::new(dispatcher);
        let (stop, stopped) = watch::channel(false);

        let running = tokio::spawn({
            let dispatcher = dispatcher.clone();
            async move { dispatcher.run(stopped).await }
        });
        a_few_passes().await;
        accounts.insert(&created("ana")).await.expect("inserts");
        until_received(&subscriber, 1).await;
        stop.send(true).expect("the loop listens");
        running.await.expect("does not panic");

        assert_eq!(faults.reported(), ["fake repository outage"]);
    }
}
