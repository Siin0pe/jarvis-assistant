//! The HUD's event feed: each window that subscribes gets the
//! core's state, then the bus's events, over a channel it opened.
//!
//! A `tauri::ipc::Channel`, not Tauri events: Tauri's guide says its event
//! system « is not designed for low latency or high throughput situations »,
//! and that channels are « designed to be fast and deliver ordered data »,
//! used inside Tauri for streams such as a download's progress or a child
//! process's output (<https://v2.tauri.app/develop/calling-frontend/#channels>).
//! The bus publishes up to 30 events a second while Jarvis answers, and
//! the HUD's state depends on their order.
//!
//! Each feed is one task, owned by [`Feeds`] under its window's label: it
//! stops when its window is destroyed, when the page subscribes again (a
//! reload), when the webview end is gone, or when Jarvis stops.

mod follow;
mod ports;

use std::collections::HashMap;
use std::sync::Arc;

use jarvis_core::EventBus;
use parking_lot::Mutex;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio_util::sync::{CancellationToken, DropGuard};

pub(crate) use follow::End;
use follow::Follower;
pub use ports::{CoreState, FeedSink, SinkClosed, Snapshots};

/// The open feeds, one per window, and what they read.
pub struct Feeds {
    bus: EventBus,
    snapshots: Arc<dyn Snapshots>,
    open: Mutex<HashMap<String, Subscription>>,
}

/// An open feed: dropping it cancels its task.
struct Subscription {
    acks: Arc<Notify>,
    _stop: DropGuard,
}

impl std::fmt::Debug for Feeds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Feeds")
            .field("open", &self.open.lock().keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl Feeds {
    /// No feed open yet; each will follow `bus` and read the core's state
    /// from `snapshots`.
    #[must_use]
    pub fn new(bus: EventBus, snapshots: Arc<dyn Snapshots>) -> Self {
        Self {
            bus,
            snapshots,
            open: Mutex::new(HashMap::new()),
        }
    }

    /// Opens the feed of `window` toward `sink`, and closes the one it had
    /// (its page was reloaded). Must run inside the Tokio runtime.
    pub(crate) fn subscribe(&self, window: &str, sink: Arc<dyn FeedSink>) -> JoinHandle<End> {
        // Subscribed before the first snapshot's `seq` is read: no event
        // past it can be missing.
        let events = self.bus.subscribe();
        let cancel = CancellationToken::new();
        let acks = Arc::new(Notify::new());
        // Registered before the task starts: the page's acknowledgment of
        // the first snapshot finds this feed, not the one it replaces.
        let replaced = self.open.lock().insert(
            // A copy: the feed keeps the window's label.
            window.to_owned(),
            Subscription {
                acks: Arc::clone(&acks),
                _stop: cancel.clone().drop_guard(),
            },
        );
        drop(replaced);
        let follower = Follower {
            bus: self.bus.clone(),
            snapshots: Arc::clone(&self.snapshots),
            sink,
            acks,
            cancel,
        };
        tokio::spawn(async move {
            let end = follower.run(events).await;
            tracing::debug!(?end, "a feed of the HUD ended");
            end
        })
    }

    /// The page of `window` applied the last message: the next can go.
    pub(crate) fn ack(&self, window: &str) {
        if let Some(subscription) = self.open.lock().get(window) {
            // One permit at most: acks the feed did not ask for give no
            // more messages in flight.
            subscription.acks.notify_one();
        }
    }

    /// Closes the feed of `window`, destroyed.
    pub(crate) fn close(&self, window: &str) {
        drop(self.open.lock().remove(window));
    }

    /// Closes every feed: Jarvis stops.
    pub(crate) fn close_all(&self) {
        drop(std::mem::take(&mut *self.open.lock()));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    use jarvis_core::EVENTS_KEPT;
    use jarvis_protocol::mock::outcomes;
    use jarvis_protocol::{Event, Feed};
    use tokio::sync::mpsc;

    use super::{Arc, CoreState, End, EventBus, FeedSink, Feeds, SinkClosed, Snapshots};

    const WAIT: Duration = Duration::from_secs(5);

    /// The page's end: keeps what it receives, or refuses it once closed.
    struct Page {
        received: mpsc::Sender<Feed>,
        closed: parking_lot::Mutex<bool>,
    }

    impl FeedSink for Page {
        fn send(&self, feed: Feed) -> Result<(), SinkClosed> {
            if *self.closed.lock() {
                return Err(SinkClosed);
            }
            self.received.try_send(feed).map_err(|_full| SinkClosed)
        }
    }

    /// The core's state at rest on `bus`, and how many times it was read.
    struct Core {
        bus: EventBus,
        reads: AtomicUsize,
    }

    impl Snapshots for Core {
        fn snapshot(&self) -> CoreState {
            self.reads.fetch_add(1, Ordering::SeqCst);
            CoreState {
                seq: self.bus.last_seq(),
                session: None,
                status: outcomes::at_rest(),
            }
        }
    }

    struct Setup {
        bus: EventBus,
        core: Arc<Core>,
        feeds: Feeds,
    }

    fn setup() -> Setup {
        let bus = EventBus::new();
        let core = Arc::new(Core {
            bus: bus.clone(),
            reads: AtomicUsize::new(0),
        });
        let feeds = Feeds::new(bus.clone(), core.clone());
        Setup { bus, core, feeds }
    }

    fn page() -> (Arc<Page>, mpsc::Receiver<Feed>) {
        let (sender, receiver) = mpsc::channel(16);
        let page = Arc::new(Page {
            received: sender,
            closed: parking_lot::Mutex::new(false),
        });
        (page, receiver)
    }

    async fn next(receiver: &mut mpsc::Receiver<Feed>) -> Feed {
        tokio::time::timeout(WAIT, receiver.recv())
            .await
            .expect("a message in time")
            .expect("the feed is open")
    }

    fn publish(bus: &EventBus, count: usize) {
        for _ in 0..count {
            bus.publish(None, Event::VoiceOutput { enabled: true });
        }
    }

    /// The `seq` of the events received until `last` is reached, acking
    /// each message.
    async fn events_until(
        feeds: &Feeds,
        receiver: &mut mpsc::Receiver<Feed>,
        last: u64,
    ) -> Vec<u64> {
        let mut seqs = Vec::new();
        while seqs.last() != Some(&last) {
            let Feed::Events { events } = next(receiver).await else {
                panic!("events expected");
            };
            seqs.extend(events.iter().map(|envelope| envelope.seq));
            feeds.ack("main");
        }
        seqs
    }

    #[tokio::test]
    async fn a_feed_opens_with_the_core_state_then_every_event_in_order() {
        let s = setup();
        publish(&s.bus, 2);
        let (page, mut receiver) = page();
        let _task = s.feeds.subscribe("main", page);

        let Feed::Snapshot { missed, seq, .. } = next(&mut receiver).await else {
            panic!("a snapshot first");
        };
        assert_eq!((missed, seq), (0, 2));
        s.feeds.ack("main");
        publish(&s.bus, 50);
        let seqs = events_until(&s.feeds, &mut receiver, 52).await;
        assert_eq!(seqs, (3..=52).collect::<Vec<_>>());
    }

    #[tokio::test]
    async fn nothing_more_is_sent_until_the_page_acknowledges() {
        let s = setup();
        let (page, mut receiver) = page();
        let _task = s.feeds.subscribe("main", page);
        assert!(matches!(next(&mut receiver).await, Feed::Snapshot { .. }));
        publish(&s.bus, 10);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(receiver.try_recv().is_err(), "the page has not acked");

        s.feeds.ack("main");
        let Feed::Events { events } = next(&mut receiver).await else {
            panic!("events expected");
        };
        assert_eq!(events.len(), 10, "everything waiting, in one batch");
    }

    #[tokio::test]
    async fn a_page_that_fell_behind_gets_the_state_again_then_the_events_after_it() {
        let s = setup();
        let (page, mut receiver) = page();
        let _task = s.feeds.subscribe("main", page);
        assert!(matches!(next(&mut receiver).await, Feed::Snapshot { .. }));

        // The page reads nothing while the bus goes past what it keeps.
        let published = EVENTS_KEPT + 10;
        publish(&s.bus, published);
        s.feeds.ack("main");

        let Feed::Snapshot { missed, seq, .. } = next(&mut receiver).await else {
            panic!("the state again, not the events left");
        };
        assert_eq!(
            missed, 10,
            "the bus kept the rest, then the snapshot replaced them"
        );
        assert_eq!(seq, published as u64);
        assert_eq!(s.core.reads.load(Ordering::SeqCst), 2);

        s.feeds.ack("main");
        publish(&s.bus, 1);
        let seqs = events_until(&s.feeds, &mut receiver, published as u64 + 1).await;
        assert_eq!(seqs, [published as u64 + 1]);
    }

    /// A page that acknowledges each message as soon as it is sent.
    struct QuickPage {
        feeds: Arc<Feeds>,
        received: mpsc::Sender<Feed>,
    }

    impl FeedSink for QuickPage {
        fn send(&self, feed: Feed) -> Result<(), SinkClosed> {
            self.received.try_send(feed).map_err(|_full| SinkClosed)?;
            self.feeds.ack("main");
            Ok(())
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn an_acknowledgment_of_the_first_snapshot_is_never_lost() {
        let s = setup();
        let feeds = Arc::new(s.feeds);
        for _ in 0..50 {
            let (sender, mut receiver) = mpsc::channel(16);
            let page = Arc::new(QuickPage {
                feeds: Arc::clone(&feeds),
                received: sender,
            });
            let _task = feeds.subscribe("main", page);
            assert!(matches!(next(&mut receiver).await, Feed::Snapshot { .. }));
            publish(&s.bus, 1);
            assert!(
                matches!(next(&mut receiver).await, Feed::Events { .. }),
                "the feed waits for an acknowledgment it was given"
            );
        }
    }

    #[tokio::test]
    async fn a_closed_window_ends_its_feed() {
        let s = setup();
        let (page, mut receiver) = page();
        let task = s.feeds.subscribe("main", page);
        assert!(matches!(next(&mut receiver).await, Feed::Snapshot { .. }));
        s.feeds.close("main");
        let end = tokio::time::timeout(WAIT, task).await.unwrap().unwrap();
        assert_eq!(end, End::Cancelled);
    }

    #[tokio::test]
    async fn a_page_that_subscribes_again_ends_its_previous_feed() {
        let s = setup();
        let (first, _first_receiver) = page();
        let previous = s.feeds.subscribe("main", first);
        let (second, mut receiver) = page();
        let _task = s.feeds.subscribe("main", second);
        let end = tokio::time::timeout(WAIT, previous).await.unwrap().unwrap();
        assert_eq!(end, End::Cancelled);
        assert!(matches!(next(&mut receiver).await, Feed::Snapshot { .. }));
    }

    #[tokio::test]
    async fn a_gone_page_ends_its_feed() {
        let s = setup();
        let (page, mut receiver) = page();
        let task = s.feeds.subscribe("main", page.clone());
        assert!(matches!(next(&mut receiver).await, Feed::Snapshot { .. }));
        *page.closed.lock() = true;
        s.feeds.ack("main");
        publish(&s.bus, 1);
        let end = tokio::time::timeout(WAIT, task).await.unwrap().unwrap();
        assert_eq!(end, End::SinkClosed);
    }

    #[tokio::test]
    async fn every_feed_ends_when_jarvis_stops() {
        let s = setup();
        let (main, _main_receiver) = page();
        let (other, _other_receiver) = page();
        let tasks = [
            s.feeds.subscribe("main", main),
            s.feeds.subscribe("other", other),
        ];
        s.feeds.close_all();
        for task in tasks {
            let end = tokio::time::timeout(WAIT, task).await.unwrap().unwrap();
            assert_eq!(end, End::Cancelled);
        }
    }
}
