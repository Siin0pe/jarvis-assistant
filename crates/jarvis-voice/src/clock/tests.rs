//! The stepped clock and the system clock's wake (JAR-129, ADR-0068).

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
