//! Linux: the child is started from a thread that lives as long as Jarvis,
//! so the kernel's parent-death signal never fires while Jarvis runs; and a
//! start from outside a runtime is the error its caller can read.

#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests panic on unexpected errors"
)]

#[path = "support/child.rs"]
mod child;

use std::time::Duration;

use jarvis_process::{Child, Pipes};

use child::shell;

/// The kernel ties the parent-death signal to the *thread* that started the
/// child. A child started from a short-lived thread would die with it;
/// `jarvis-process` starts every child from its own long-lived thread.
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn a_child_outlives_the_thread_that_asked_for_it() {
    let runtime = tokio::runtime::Handle::current();
    let mut child = std::thread::spawn(move || {
        runtime.block_on(Child::spawn(shell("sleep 30"), Pipes::Drained))
    })
    .join()
    .expect("the starting thread ends")
    .expect("the child starts");

    let ended = tokio::time::timeout(Duration::from_secs(1), child.wait()).await;
    assert!(
        ended.is_err(),
        "the child died with its starting thread: {ended:?}"
    );
    child.kill().await.unwrap();
}

/// A start outside any tokio runtime cannot register the child: it is the
/// error of the start, never a panic.
#[test]
fn a_start_outside_a_runtime_is_an_error() {
    use std::future::Future as _;
    use std::task::{Context, Waker};

    let mut start = std::pin::pin!(Child::spawn(shell("exit 0"), Pipes::Drained));
    let mut context = Context::from_waker(Waker::noop());
    match start.as_mut().poll(&mut context) {
        std::task::Poll::Ready(Ok(_child)) => panic!("a child started without a runtime"),
        std::task::Poll::Ready(Err(error)) => {
            assert_eq!(error.kind(), std::io::ErrorKind::Other, "{error}");
            let text = error.to_string();
            assert!(
                text.contains("runtime") || text.contains("reactor"),
                "{text}"
            );
        }
        std::task::Poll::Pending => panic!("the start waits for a runtime that is not there"),
    }
}
