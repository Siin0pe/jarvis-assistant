//! The time the voice reads: the system's, or one a test steps by hand.
//!
//! The voice and its benches run on real threads, and a real-time test's
//! result depends on the machine's load (ADR-0068). [`Clock`] is
//! the port they read time through: [`SystemClock`] in the application and
//! in the benches, [`SteppedClock`] in a test that wants an exact result.
//!
//! A manual clock cannot choose which thread runs first, so
//! [`SteppedClock`] steps the threads: every thread that sleeps on it holds
//! a [`WorkerGuard`], and [`SteppedClock::advance`] wakes the sleepers that
//! are due, one deadline at a time, and waits until each has slept again,
//! blocked on a watched channel it cannot leave, or finished before it moves
//! on. A worker that never settles fails the step
//! with a clear message, rather than letting nextest's 30 s limit end the
//! test with no reason.
//!
//! ```
//! use std::sync::Arc;
//! use std::sync::mpsc;
//! use std::time::Duration;
//!
//! use jarvis_voice::clock::{Clock, SteppedClock};
//!
//! let clock = Arc::new(SteppedClock::new());
//! let worker_clock = Arc::clone(&clock);
//! let (ready, registered) = mpsc::channel();
//! let done = std::thread::spawn(move || {
//!     let _worker = worker_clock.worker();
//!     ready.send(()).expect("the test drives the clock");
//!     worker_clock.sleep_until(Duration::from_millis(20));
//! });
//! registered.recv().expect("the worker registered");
//! // The worker reaches its sleep, then this step wakes it at 20 ms.
//! clock.advance(Duration::ZERO);
//! clock.advance(Duration::from_millis(20));
//! done.join().expect("the worker ends");
//! assert_eq!(clock.now(), Duration::from_millis(20));
//! ```

use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

mod queue;
pub use queue::{QueueEvent, QueueId};

/// Time as the voice sees it.
///
/// A clock never goes backwards. Its origin is its own: only differences
/// between two readings are meaningful, as with [`Instant`].
pub trait Clock: Send + Sync + std::fmt::Debug {
    /// Time since the clock started.
    fn now(&self) -> Duration;

    /// Returns once `deadline`, counted from the clock's start, has passed.
    ///
    /// # Panics
    ///
    /// [`SteppedClock`] panics when the calling thread holds no
    /// [`WorkerGuard`], and when a woken worker does not settle.
    fn sleep_until(&self, deadline: Duration);

    /// Returns once `duration` has passed on this clock.
    fn sleep(&self, duration: Duration) {
        self.sleep_until(self.now().saturating_add(duration));
    }

    /// Wakes the threads sleeping on this clock, without moving time: each
    /// re-checks the condition it waits for (the listening loop's
    /// command).
    ///
    /// The default does nothing: a clock whose sleeps cannot be cut short
    /// need not implement it, and a caller must not rely on `wake` to end a
    /// sleep on such a clock.
    fn wake(&self) {}

    /// Registers the calling thread as one of this clock's workers, for a
    /// thread built around a `dyn Clock`: a [`SteppedClock`] then knows the
    /// thread to wake and to wait for, and its guard must live as long as
    /// the thread.
    ///
    /// The default returns `None`: a clock that never steps its sleepers
    /// needs no registration (ADR-0068).
    fn register_worker(&self) -> Option<Box<dyn Worker + '_>> {
        None
    }

    /// Registers a channel of `capacity` messages between this clock's
    /// workers: a [`SteppedClock`] then tells a worker blocked on it from
    /// one still working (ADR-0194).
    ///
    /// The default returns `None`: a clock that never steps its sleepers
    /// watches no channel.
    fn register_queue(&self, _capacity: usize) -> Option<QueueId> {
        None
    }

    /// Records what the calling thread does with a registered channel.
    ///
    /// The default does nothing, as [`register_queue`](Self::register_queue)
    /// registers none.
    fn queue_event(&self, _queue: QueueId, _event: QueueEvent) {}
}

/// A thread registered with a clock that steps its sleepers: its guard was
/// taken through [`Clock::register_worker`] and lives as long as the
/// thread (ADR-0068).
pub trait Worker {}

/// The system's monotonic clock.
///
/// A sleep can be cut short by [`Clock::wake`], so a thread told of a
/// command while it waits for the next frame applies it at once.
#[derive(Debug, Clone)]
pub struct SystemClock {
    started: Instant,
    waker: Arc<Waker>,
}

/// What [`SystemClock::wake`] and its sleepers share.
#[derive(Debug, Default)]
struct Waker {
    /// Bumped by every wake: a sleeper that sees it change returns.
    generation: Mutex<u64>,
    changed: Condvar,
}

impl SystemClock {
    /// A clock that starts now.
    #[must_use]
    pub fn start() -> Self {
        Self {
            started: Instant::now(),
            waker: Arc::new(Waker::default()),
        }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn sleep_until(&self, deadline: Duration) {
        let mut generation = self.waker.generation.lock();
        loop {
            let now = self.now();
            if now >= deadline {
                return;
            }
            let seen = *generation;
            self.waker
                .changed
                .wait_for(&mut generation, deadline.saturating_sub(now));
            if *generation != seen {
                return;
            }
        }
    }

    fn wake(&self) {
        let mut generation = self.waker.generation.lock();
        *generation = generation.wrapping_add(1);
        drop(generation);
        self.waker.changed.notify_all();
    }
}

/// How long a step waits, on the wall clock, for a worker it woke to sleep
/// again or finish, before the test is declared hung: below nextest's 30 s
/// limit, and far above any step of a test that runs correctly.
const HANG_TIMEOUT: Duration = Duration::from_secs(5);

/// A clock that moves only when a test advances it, and that steps the real
/// threads sleeping on it.
///
/// Each thread that sleeps on it holds a [`WorkerGuard`] for its whole
/// life. [`advance`](Self::advance) moves time to the next deadline that is
/// due, at most the step's target, wakes that one worker, and waits until
/// it sleeps again, blocks on a channel it cannot leave, or finishes; it
/// repeats until no deadline of the step is left, then sets the clock to the
/// target. Two sleepers due at the same
/// instant wake in the order their guards were taken, so a run is the same
/// every time.
///
/// One thread, the test's, calls [`advance`](Self::advance); the workers
/// only read and sleep. A worker that waits on something the clock does not
/// see (a channel not registered with it, a condition no step can change)
/// fails the step with the worker's id and a hint, instead of hanging the
/// test.
#[derive(Debug)]
pub struct SteppedClock {
    inner: Mutex<Inner>,
    changed: Condvar,
    hang_timeout: Duration,
}

impl SteppedClock {
    /// A clock at zero, whose steps fail after the five-second hang timeout.
    #[must_use]
    pub fn new() -> Self {
        Self::with_hang_timeout(HANG_TIMEOUT)
    }

    /// A clock at zero whose steps fail after `hang_timeout` instead of the
    /// default five seconds: a test of the failure itself takes a short one.
    fn with_hang_timeout(hang_timeout: Duration) -> Self {
        Self {
            inner: Mutex::new(Inner::default()),
            changed: Condvar::new(),
            hang_timeout,
        }
    }

    /// Registers the calling thread as a worker of this clock: it may sleep
    /// on it, and [`advance`](Self::advance) waits for it.
    ///
    /// Take one guard at the start of each thread that runs voice code, and
    /// keep it until the thread ends: its drop tells a step the thread is
    /// done.
    ///
    /// # Panics
    ///
    /// When the thread already holds a guard: one guard per thread.
    #[must_use]
    pub fn worker(&self) -> WorkerGuard<'_> {
        let thread = std::thread::current().id();
        let mut inner = self.inner.lock();
        assert!(
            !inner.workers.contains_key(&thread),
            "thread {thread:?} already holds a WorkerGuard; take one per thread"
        );
        let id = inner.next_id;
        inner.next_id += 1;
        inner.workers.insert(
            thread,
            Registered {
                id,
                state: State::Running,
            },
        );
        self.changed.notify_all();
        WorkerGuard {
            clock: self,
            thread,
            _thread_bound: PhantomData,
        }
    }

    /// Moves the clock forward by `step`, stepping the workers that are due.
    ///
    /// A worker that was woken and, within the hang timeout, neither slept
    /// again, blocked on a watched channel nor finished fails the step: its
    /// id and the clock's position are in the message.
    ///
    /// # Panics
    ///
    /// When called from a worker thread, or when a woken worker does not
    /// settle within the hang timeout.
    pub fn advance(&self, step: Duration) {
        let driver = std::thread::current().id();
        let mut inner = self.inner.lock();
        assert!(
            !inner.workers.contains_key(&driver),
            "a worker thread cannot advance the stepped clock; the test's own thread does"
        );
        let target = inner.now.saturating_add(step);
        loop {
            // A worker that can move is doing the step it was woken for, or
            // has a message to take or room to send: wait for it to sleep,
            // block or finish before moving time.
            let running = inner.workers.iter().find_map(|(thread, worker)| {
                inner
                    .can_move(&worker.state)
                    .then_some((*thread, worker.id))
            });
            if let Some((thread, id)) = running {
                if self
                    .changed
                    .wait_for(&mut inner, self.hang_timeout)
                    .timed_out()
                {
                    panic!(
                        "worker {id} ({thread:?}) was woken by the stepped clock but did not \
                         sleep again or finish within {:?}, the clock at {:?}: it waits for \
                         something the test never provides, or the clock was not advanced",
                        self.hang_timeout, inner.now
                    );
                }
                continue;
            }
            // Wake the earliest deadline of the step, one worker at a time,
            // so two sleepers never race for the same instant.
            let due = inner
                .workers
                .iter()
                .filter_map(|(thread, worker)| match &worker.state {
                    State::Asleep(deadline) if *deadline <= target => {
                        Some((*deadline, worker.id, *thread))
                    }
                    _ => None,
                })
                .min_by_key(|&(deadline, id, _)| (deadline, id));
            let Some((deadline, _, thread)) = due else {
                inner.now = target;
                return;
            };
            inner.now = inner.now.max(deadline);
            if let Some(worker) = inner.workers.get_mut(&thread) {
                worker.state = State::Running;
            }
            self.changed.notify_all();
        }
    }

    /// Waits until `count` threads have registered as workers of this clock
    /// with [`Clock::register_worker`], finished ones included, before a test
    /// moves time.
    ///
    /// A test that drives several threads waits for them here: time must not
    /// pass before the threads an operation starts have registered, or a
    /// deadline they set late would count from a modified clock.
    ///
    /// # Panics
    ///
    /// When fewer than `count` workers register within the hang timeout.
    pub fn wait_for_workers(&self, count: usize) {
        let mut inner = self.inner.lock();
        loop {
            let registered = inner.workers.len();
            if registered >= count {
                return;
            }
            if self
                .changed
                .wait_for(&mut inner, self.hang_timeout)
                .timed_out()
            {
                panic!(
                    "only {registered} of {count} worker(s) registered with the stepped clock \
                     within {:?}",
                    self.hang_timeout
                );
            }
        }
    }
}

impl Default for SteppedClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SteppedClock {
    fn now(&self) -> Duration {
        self.inner.lock().now
    }

    fn sleep_until(&self, deadline: Duration) {
        let thread = std::thread::current().id();
        let mut inner = self.inner.lock();
        assert!(
            inner.workers.contains_key(&thread),
            "thread {thread:?} sleeps on a stepped clock without a WorkerGuard; take \
             `clock.worker()` when the thread starts"
        );
        if deadline <= inner.now {
            return;
        }
        if let Some(worker) = inner.workers.get_mut(&thread) {
            worker.state = State::Asleep(deadline);
        }
        self.changed.notify_all();
        loop {
            let outcome = self.changed.wait_for(&mut inner, self.hang_timeout);
            // `Running`: the step that woke us moved the clock to our
            // deadline, or `wake` cut the sleep short to re-check a
            // condition. `Done`: the guard was dropped, the thread is done
            // with the clock.
            let woken = matches!(
                inner.workers.get(&thread).map(|worker| &worker.state),
                Some(State::Running | State::Done)
            );
            if woken {
                return;
            }
            assert!(
                !outcome.timed_out(),
                "a worker slept at {deadline:?} on the stepped clock, now at {:?}, but the \
                 test did not advance it within {:?}: advance it in steps until the thread \
                 wakes",
                inner.now,
                self.hang_timeout
            );
        }
    }

    fn wake(&self) {
        let mut inner = self.inner.lock();
        for worker in inner.workers.values_mut() {
            if matches!(worker.state, State::Asleep(_)) {
                worker.state = State::Running;
            }
        }
        drop(inner);
        self.changed.notify_all();
    }

    fn register_worker(&self) -> Option<Box<dyn Worker + '_>> {
        Some(Box::new(self.worker()))
    }

    fn register_queue(&self, capacity: usize) -> Option<QueueId> {
        let mut inner = self.inner.lock();
        inner.queues.push(Queue {
            capacity,
            offered: 0,
        });
        Some(QueueId(inner.queues.len() - 1))
    }

    fn queue_event(&self, QueueId(queue): QueueId, event: QueueEvent) {
        let thread = std::thread::current().id();
        let mut inner = self.inner.lock();
        match event {
            QueueEvent::Offered => {
                if let Some(queue) = inner.queues.get_mut(queue) {
                    queue.offered = queue.offered.saturating_add(1);
                }
            }
            QueueEvent::Withdrawn | QueueEvent::Taken => {
                if let Some(queue) = inner.queues.get_mut(queue) {
                    queue.offered = queue.offered.saturating_sub(1);
                }
            }
            QueueEvent::BlockedSend => inner.set_state(thread, State::Sending(queue)),
            QueueEvent::BlockedReceive => inner.set_state(thread, State::Receiving(queue)),
            QueueEvent::Resumed => inner.set_state(thread, State::Running),
        }
        drop(inner);
        self.changed.notify_all();
    }
}

/// State shared by the clock, its sleepers and the test's thread.
#[derive(Debug, Default)]
struct Inner {
    /// The clock's position.
    now: Duration,
    /// Registration order, which breaks ties between equal deadlines.
    next_id: u64,
    /// Every worker of the clock, by thread.
    workers: HashMap<ThreadId, Registered>,
    /// Every channel registered, at the index its [`QueueId`] holds.
    queues: Vec<Queue>,
}

impl Inner {
    /// Records what `thread` does; a thread that is not a worker never holds
    /// up a step.
    fn set_state(&mut self, thread: ThreadId, state: State) {
        if let Some(worker) = self.workers.get_mut(&thread) {
            worker.state = state;
        }
    }

    /// Whether a worker in `state` goes on without time moving.
    fn can_move(&self, state: &State) -> bool {
        match *state {
            State::Running => true,
            State::Receiving(queue) => self.queues.get(queue).is_some_and(|q| q.offered > 0),
            State::Sending(queue) => self
                .queues
                .get(queue)
                .is_some_and(|q| q.offered <= q.capacity),
            State::Asleep(_) | State::Done => false,
        }
    }
}

/// A channel registered with a [`SteppedClock`].
#[derive(Debug)]
struct Queue {
    capacity: usize,
    /// Messages sent or being sent, and not yet received.
    offered: usize,
}

/// A worker of a [`SteppedClock`].
#[derive(Debug)]
struct Registered {
    /// Position in the registration order.
    id: u64,
    /// What it is doing, as the driver sees it.
    state: State,
}

/// What a worker is doing.
#[derive(Debug)]
enum State {
    /// Awake, doing its step.
    Running,
    /// Blocked in `sleep_until` until this deadline.
    Asleep(Duration),
    /// In a send on this channel.
    Sending(usize),
    /// In a receive on this channel.
    Receiving(usize),
    /// Its guard was dropped: the thread is done.
    Done,
}

/// Keeps a thread registered with a [`SteppedClock`] for as long as it
/// lives: dropping it tells the clock the thread finished.
///
/// It is not `Send`: a guard dropped on another thread would mark the wrong
/// worker done.
#[derive(Debug)]
pub struct WorkerGuard<'a> {
    clock: &'a SteppedClock,
    thread: ThreadId,
    _thread_bound: PhantomData<*const ()>,
}

impl Worker for WorkerGuard<'_> {}

impl Drop for WorkerGuard<'_> {
    fn drop(&mut self) {
        let mut inner = self.clock.inner.lock();
        if let Some(worker) = inner.workers.get_mut(&self.thread) {
            worker.state = State::Done;
        }
        drop(inner);
        self.clock.changed.notify_all();
    }
}

/// Now, in milliseconds since the Unix epoch: when a block was read, which
/// `voice.final`'s end of speech counts back from.
pub(crate) fn epoch_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests;
