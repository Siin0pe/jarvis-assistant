//! The time a bench reads: the system's, or one a test steps by hand.
//!
//! The voice and the benches run on real threads, and a real-time test's
//! result depends on the machine's load (JAR-129). [`Clock`] is the port
//! they read time through: [`SystemClock`] in the application and in the
//! benches, [`SteppedClock`] in a test that wants an exact result.
//!
//! A manual clock cannot choose which thread runs first, so
//! [`SteppedClock`] steps the threads: every thread that sleeps on it holds
//! a [`WorkerGuard`], and [`SteppedClock::advance`] wakes the sleepers that
//! are due, one deadline at a time, and waits until each has slept again or
//! finished before it moves on. A worker that never settles fails the step
//! with a clear message, rather than letting nextest's 30 s limit end the
//! test with no reason.
//!
//! ```
//! use std::sync::Arc;
//! use std::sync::mpsc;
//! use std::time::Duration;
//!
//! use jarvis_bench::clock::{Clock, SteppedClock};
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
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use parking_lot::{Condvar, Mutex};

/// Time as a bench sees it.
///
/// A clock never goes backwards. Its origin is its own: only differences
/// between two readings are meaningful, as with [`Instant`].
pub trait Clock: Send + Sync {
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
}

/// The system's monotonic clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SystemClock {
    started: Instant,
}

impl SystemClock {
    /// A clock that starts now.
    #[must_use]
    pub fn start() -> Self {
        Self {
            started: Instant::now(),
        }
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn sleep_until(&self, deadline: Duration) {
        let now = self.now();
        if deadline > now {
            std::thread::sleep(deadline.saturating_sub(now));
        }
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
/// it sleeps again or finishes; it repeats until no deadline of the step is
/// left, then sets the clock to the target. Two sleepers due at the same
/// instant wake in the order their guards were taken, so a run is the same
/// every time.
///
/// One thread, the test's, calls [`advance`](Self::advance); the workers
/// only read and sleep. A worker that waits on a channel the test never
/// feeds, or on a condition no step can change, fails the step with the
/// worker's id and a hint, instead of hanging the test.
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
            Worker {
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
    /// A worker that was woken and neither slept again nor finished within
    /// the hang timeout fails the step: its id and the clock's position are
    /// in the message.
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
            // A worker that is running is doing the step it was woken for:
            // wait for it to sleep again or finish before moving time.
            let running = inner.workers.iter().find_map(|(thread, worker)| {
                matches!(&worker.state, State::Running).then_some((*thread, worker.id))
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
            let woken = match inner.workers.get(&thread).map(|worker| &worker.state) {
                // The step that woke us moved the clock to our deadline.
                Some(State::Running) => inner.now >= deadline,
                // The guard was dropped: the thread is done with the clock.
                Some(State::Done) => true,
                _ => false,
            };
            if woken {
                return;
            }
            if outcome.timed_out() {
                panic!(
                    "a worker slept at {deadline:?} on the stepped clock, now at {:?}, but the \
                     test did not advance it within {:?}: advance it in steps until the thread \
                     wakes",
                    inner.now, self.hang_timeout
                );
            }
        }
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
    workers: HashMap<ThreadId, Worker>,
}

/// A worker of a [`SteppedClock`].
#[derive(Debug)]
struct Worker {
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc;

    use super::*;

    /// The message of a panic caught by [`std::panic::catch_unwind`].
    fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
        payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or_default()
    }

    #[test]
    fn a_worker_that_never_settles_fails_the_step_with_a_clear_message() {
        // A short timeout keeps the failure test fast; the default is what
        // a hanging test meets.
        let clock = Arc::new(SteppedClock::with_hang_timeout(Duration::from_millis(100)));
        let stop = Arc::new(AtomicBool::new(false));
        let (ready, registered) = mpsc::channel();
        let worker_clock = Arc::clone(&clock);
        let worker_stop = Arc::clone(&stop);
        let worker = std::thread::spawn(move || {
            let _worker = worker_clock.worker();
            ready.send(()).expect("the test drives the clock");
            // Woken by the step, it never sleeps again: the step must not
            // wait for it forever.
            while !worker_stop.load(Ordering::Acquire) {
                std::thread::yield_now();
            }
        });
        registered.recv().expect("the worker registered");
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            clock.advance(Duration::from_millis(10));
        }));
        stop.store(true, Ordering::Release);
        worker.join().expect("the worker ends");
        let payload = outcome.expect_err("the step fails");
        let text = panic_message(payload.as_ref());
        assert!(text.contains("did not sleep again or finish"), "{text}");
    }

    #[test]
    fn a_worker_wakes_exactly_at_its_deadline() {
        let clock = Arc::new(SteppedClock::new());
        let (ready, registered) = mpsc::channel();
        let worker_clock = Arc::clone(&clock);
        let worker = std::thread::spawn(move || {
            let _worker = worker_clock.worker();
            ready.send(()).expect("the test drives the clock");
            worker_clock.sleep_until(Duration::from_millis(30));
            worker_clock.now()
        });
        registered.recv().expect("the worker registered");
        clock.advance(Duration::ZERO);
        clock.advance(Duration::from_millis(10));
        assert_eq!(clock.now(), Duration::from_millis(10));
        clock.advance(Duration::from_millis(10));
        assert_eq!(clock.now(), Duration::from_millis(20));
        clock.advance(Duration::from_millis(10));
        assert_eq!(
            worker.join().expect("the worker ends"),
            Duration::from_millis(30)
        );
        assert_eq!(clock.now(), Duration::from_millis(30));
    }
}
