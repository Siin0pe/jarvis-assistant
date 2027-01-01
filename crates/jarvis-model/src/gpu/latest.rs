//! The last reading of a slow counter, refreshed beside the telemetry: a
//! tick takes what is known and never waits for Windows.

use std::sync::Arc;
use std::time::Duration;

use futures::FutureExt as _;
use parking_lot::Mutex;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::counters::CardUse;

/// How old a reading grows before the next tick asks for another.
const REFRESH: Duration = Duration::from_secs(5);

/// Reads the card a process computes on. Blocks.
type Read = dyn Fn(u32) -> Option<CardUse> + Send + Sync;

/// The last [`CardUse`] of a process, read at most every [`REFRESH`], one
/// reading at a time however long it takes.
pub(crate) struct Latest {
    read: Arc<Read>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// The process the values are of.
    process: Option<u32>,
    known: Option<CardUse>,
    asked: Option<Instant>,
    /// The reading under way, on the blocking pool, and its process. A
    /// blocking read cannot be cancelled: it is waited for, never doubled.
    running: Option<(u32, JoinHandle<Option<CardUse>>)>,
}

impl std::fmt::Debug for Latest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Latest").finish_non_exhaustive()
    }
}

impl Latest {
    /// The readings of `read`, none asked for yet.
    pub(crate) fn new(read: impl Fn(u32) -> Option<CardUse> + Send + Sync + 'static) -> Self {
        Self {
            read: Arc::new(read),
            state: Mutex::default(),
        }
    }

    /// What is known of `process`'s card, asking for a new reading when it
    /// is due; empty until the first one is back. Needs a tokio runtime.
    pub(crate) fn of(&self, process: u32) -> CardUse {
        let mut state = self.state.lock();
        if state.process != Some(process) {
            // The server restarted, maybe on another card.
            state.process = Some(process);
            state.known = None;
            state.asked = None;
        }
        if let Some((of, mut running)) = state.running.take() {
            match (&mut running).now_or_never() {
                // Not over yet.
                None => state.running = Some((of, running)),
                Some(Ok(read)) if of == process => state.known = read,
                Some(Ok(_)) => {}
                Some(Err(err)) => {
                    tracing::debug!(error = %err, "reading the card's counters stopped");
                    state.known = None;
                }
            }
        }
        let due = state.asked.is_none_or(|asked| asked.elapsed() >= REFRESH);
        if due && state.running.is_none() {
            state.asked = Some(Instant::now());
            let read = Arc::clone(&self.read);
            state.running = Some((process, tokio::task::spawn_blocking(move || read(process))));
        }
        state.known.unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test setup outside #[test] functions")]

    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::mpsc;

    use jarvis_protocol::Mib;

    use super::{Arc, CardUse, Duration, Latest, Mutex, REFRESH};

    fn using(mib: u32) -> CardUse {
        CardUse {
            used: Some(Mib::new(mib)),
            percent: None,
        }
    }

    /// Asks until the reading under way is back.
    async fn settled(latest: &Latest, process: u32) -> CardUse {
        for _ in 0..1_000 {
            let known = latest.of(process);
            if known != CardUse::default() {
                return known;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        CardUse::default()
    }

    #[tokio::test]
    async fn a_slow_reading_never_holds_a_tick_and_is_never_doubled() {
        let (answer, answers) = mpsc::channel::<()>();
        let answers = Mutex::new(answers);
        let reads = Arc::new(AtomicU32::new(0));
        let counted = Arc::clone(&reads);
        let latest = Latest::new(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            answers.lock().recv().ok()?;
            Some(using(7))
        });
        tokio::time::pause();
        for _ in 0..3 {
            assert_eq!(latest.of(42), CardUse::default());
            // Due again, but the first one is not back.
            tokio::time::advance(REFRESH).await;
        }
        tokio::time::resume();
        // Taken as soon as it is back, before another is asked for.
        answer.send(()).unwrap();
        assert_eq!(settled(&latest, 42).await, using(7));
        // The one that came due meanwhile starts once the first is back, and
        // the ticks keep the last value until then.
        assert_eq!(latest.of(42), using(7));
        assert!(reads.load(Ordering::SeqCst) <= 2);
    }

    #[tokio::test]
    async fn a_reading_too_old_is_replaced() {
        let reads = AtomicU32::new(0);
        let latest = Latest::new(move |_| Some(using(reads.fetch_add(1, Ordering::SeqCst) + 1)));
        assert_eq!(settled(&latest, 42).await, using(1));
        tokio::time::pause();
        tokio::time::advance(REFRESH).await;
        tokio::time::resume();
        for _ in 0..1_000 {
            if latest.of(42) == using(2) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        panic!("no second reading");
    }

    #[tokio::test]
    async fn another_process_never_gets_the_last_ones_values() {
        let latest = Latest::new(|process| Some(using(process)));
        assert_eq!(settled(&latest, 42).await, using(42));
        assert_eq!(latest.of(43), CardUse::default());
        assert_eq!(settled(&latest, 43).await, using(43));
    }
}
