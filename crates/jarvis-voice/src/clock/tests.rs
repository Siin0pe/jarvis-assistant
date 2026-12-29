//! The stepped clock and the system clock's wake (ADR-0068).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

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

#[test]
fn a_wake_ends_a_sleep_without_moving_the_clock() {
    let clock = Arc::new(SteppedClock::new());
    let (ready, registered) = mpsc::channel();
    let worker_clock = Arc::clone(&clock);
    let worker = std::thread::spawn(move || {
        let _worker = worker_clock.worker();
        ready.send(()).expect("the test drives the clock");
        worker_clock.sleep_until(Duration::from_millis(50));
        worker_clock.now()
    });
    registered.recv().expect("the worker registered");
    // Let the worker register its sleep.
    clock.advance(Duration::ZERO);
    clock.wake();
    assert_eq!(
        worker.join().expect("the worker ends"),
        Duration::ZERO,
        "a wake ends the sleep where the clock stands"
    );
    assert_eq!(clock.now(), Duration::ZERO);
}

#[test]
fn a_system_clock_sleeps_at_least_its_duration_and_a_wake_cuts_it_short() {
    let clock = SystemClock::start();
    clock.sleep(Duration::from_millis(20));
    assert!(clock.now() >= Duration::from_millis(20));
    let sleeping = clock.clone();
    let started = Instant::now();
    let (ready, registered) = mpsc::channel();
    let sleeper = std::thread::spawn(move || {
        ready.send(()).expect("the test wakes the sleeper");
        sleeping.sleep(Duration::from_secs(5));
    });
    registered.recv().expect("the sleeper started");
    // Give it time to enter the sleep this test then cuts short.
    std::thread::sleep(Duration::from_millis(20));
    clock.wake();
    sleeper.join().expect("the sleeper ends");
    assert!(
        started.elapsed() < Duration::from_secs(4),
        "the sleep went on: {:?}",
        started.elapsed()
    );
}

/// A test that steps several threads waits for them to register before it
/// moves time (`SteppedClock::wait_for_workers`).
#[test]
fn a_step_waits_for_the_workers_a_test_expects() {
    let clock = Arc::new(SteppedClock::new());
    let (ready, registered) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let worker_clock = Arc::clone(&clock);
    let worker = std::thread::spawn(move || {
        let _worker = worker_clock.worker();
        ready.send(()).expect("the test drives the clock");
        // Blocked on a channel, not on the clock: the driver must not wait
        // for this after the registration.
        let _released = released.recv();
    });
    registered.recv().expect("the worker registered");
    clock.wait_for_workers(1);
    release.send(()).expect("the worker is still there");
    worker.join().expect("the worker ends");
}

/// A thread behind `Arc<dyn Clock>` can register too: the speaker and the
/// bench's devices hold the port, not the concrete clock.
#[test]
fn a_clock_behind_its_port_registers_a_worker() {
    let clock = Arc::new(SteppedClock::new());
    let port: Arc<dyn Clock> = Arc::clone(&clock) as Arc<dyn Clock>;
    let (ready, registered) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let worker = std::thread::spawn(move || {
        let _worker = port.register_worker().expect("a stepped clock registers");
        ready.send(()).expect("the test drives the clock");
        let _released = released.recv();
    });
    registered.recv().expect("the worker registered");
    clock.wait_for_workers(1);
    release.send(()).expect("the worker is still there");
    worker.join().expect("the worker ends");
}

/// A worker blocked on an empty channel lets a step pass; one with a message
/// to take holds it until it has moved (ADR-0194).
#[test]
fn a_step_waits_for_a_blocked_worker_only_while_a_message_waits_for_it() {
    let clock = Arc::new(SteppedClock::with_hang_timeout(Duration::from_millis(100)));
    let queue = clock.register_queue(1).expect("a stepped clock watches it");
    let (ready, registered) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let worker_clock = Arc::clone(&clock);
    let worker = std::thread::spawn(move || {
        let _worker = worker_clock.worker();
        worker_clock.queue_event(queue, QueueEvent::BlockedReceive);
        ready.send(()).expect("the test drives the clock");
        // Never resumes: stands for a receiver that has not woken yet.
        let _released = released.recv();
    });
    registered.recv().expect("the worker registered");
    clock.advance(Duration::from_millis(10));
    assert_eq!(clock.now(), Duration::from_millis(10));
    clock.queue_event(queue, QueueEvent::Offered);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        clock.advance(Duration::from_millis(10));
    }));
    release.send(()).expect("the worker is still there");
    worker.join().expect("the worker ends");
    let payload = outcome.expect_err("the step waits for the receiver");
    let text = panic_message(payload.as_ref());
    assert!(text.contains("did not sleep again or finish"), "{text}");
}

/// A worker in a send holds a step only once the channel has room for it: a
/// withdrawn offer makes none, a taken message does (ADR-0194).
#[test]
fn a_step_waits_for_a_sending_worker_only_once_there_is_room() {
    let clock = Arc::new(SteppedClock::with_hang_timeout(Duration::from_millis(100)));
    let queue = clock.register_queue(1).expect("a stepped clock watches it");
    // One message buffered, and the worker's own.
    clock.queue_event(queue, QueueEvent::Offered);
    clock.queue_event(queue, QueueEvent::Offered);
    let (ready, registered) = mpsc::channel();
    let (release, released) = mpsc::channel::<()>();
    let worker_clock = Arc::clone(&clock);
    let worker = std::thread::spawn(move || {
        let _worker = worker_clock.worker();
        worker_clock.queue_event(queue, QueueEvent::BlockedSend);
        ready.send(()).expect("the test drives the clock");
        // Never resumes: stands for a sender that has not woken yet.
        let _released = released.recv();
    });
    registered.recv().expect("the worker registered");
    clock.queue_event(queue, QueueEvent::Offered);
    clock.queue_event(queue, QueueEvent::Withdrawn);
    clock.advance(Duration::from_millis(10));
    assert_eq!(clock.now(), Duration::from_millis(10));
    clock.queue_event(queue, QueueEvent::Taken);
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        clock.advance(Duration::from_millis(10));
    }));
    release.send(()).expect("the worker is still there");
    worker.join().expect("the worker ends");
    let payload = outcome.expect_err("the step waits for the sender");
    let text = panic_message(payload.as_ref());
    assert!(text.contains("did not sleep again or finish"), "{text}");
}

/// A worker that ended before the test waited for it still counts: a short
/// operation can finish a thread first.
#[test]
fn a_finished_worker_counts_as_registered() {
    let clock = Arc::new(SteppedClock::with_hang_timeout(Duration::from_millis(100)));
    let worker_clock = Arc::clone(&clock);
    std::thread::spawn(move || drop(worker_clock.worker()))
        .join()
        .expect("the worker ends");
    clock.wait_for_workers(1);
}
