//! Where the launch's checks run, against the fake launcher.

#![allow(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fake_server.rs"]
mod fake_server;
#[path = "support/setup.rs"]
mod setup;

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{ModelHealth, ModelServer};
use setup::{setup, timings};

/// The launch's checks (the model files' stats and the port's bind) are
/// blocking: they run on the blocking pool, never on a worker a slow network
/// share would freeze (JAR-243). The only blocking thread is held here until
/// the test releases it, so a start that did the checks inline would reach
/// the launcher before that, and one that waits for the pool cannot.
#[test]
fn the_launch_checks_run_on_the_blocking_pool() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(1)
        .enable_all()
        .build()
        .expect("a runtime");
    let (held, holding) = std::sync::mpsc::channel();
    let (release, released) = std::sync::mpsc::channel::<()>();
    let holder = runtime.spawn_blocking(move || {
        held.send(()).expect("the test waits for the thread");
        released.recv().expect("the test releases the thread");
    });
    holding.recv().expect("the blocking thread is held");
    runtime.block_on(async {
        let s = Arc::new(setup(timings()));
        let starting = {
            let s = Arc::clone(&s);
            tokio::spawn(async move { s.manager.start(&s.profile).await })
        };
        // The pool is held: a check that blocked a worker would be done, and
        // the launcher reached, well within this pause.
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            s.fake.launches(),
            0,
            "the launch did not wait for the blocking pool"
        );
        release.send(()).expect("the holder waits");
        starting.await.expect("the start task").expect("the start");
        assert_eq!(s.fake.launches(), 1);
        assert_eq!(s.manager.health().await, ModelHealth::Ready);
    });
    runtime.block_on(holder).expect("the holder");
}
