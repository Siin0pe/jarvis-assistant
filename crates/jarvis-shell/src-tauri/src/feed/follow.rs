//! One feed's task: a snapshot of the core, then the bus's events in
//! batches, one message in flight at a time; a new snapshot when the feed
//! fell behind the bus.

use std::sync::Arc;

use jarvis_core::{EVENTS_KEPT, EventBus};
use jarvis_protocol::{EventEnvelope, Feed};
use tokio::sync::Notify;
use tokio::sync::broadcast::Receiver;
use tokio::sync::broadcast::error::{RecvError, TryRecvError};
use tokio_util::sync::CancellationToken;

use super::ports::{FeedSink, Snapshots};

/// Why a feed's task ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum End {
    /// Its window closed, its page subscribed again, or Jarvis stops.
    Cancelled,
    /// The webview end of the channel is gone.
    SinkClosed,
    /// The core could not tell its state.
    SnapshotFailed,
    /// The bus is gone: Jarvis stops.
    BusClosed,
}

/// A feed's task and what it reads.
pub(crate) struct Follower {
    pub(crate) bus: EventBus,
    pub(crate) snapshots: Arc<dyn Snapshots>,
    pub(crate) sink: Arc<dyn FeedSink>,
    /// Notified by the HUD each time it applied a message (`feed_ack`).
    pub(crate) acks: Arc<Notify>,
    pub(crate) cancel: CancellationToken,
}

impl Follower {
    /// Feeds the sink until the feed is cancelled or cannot go on.
    /// `events` was subscribed before this call, so no event published
    /// after the first snapshot's `seq` is missing from it.
    ///
    /// One message is in flight at a time: the next one waits for the
    /// HUD's acknowledgment. A HUD that stops reading so leaves its events
    /// in the bus's bounded buffer (ADR-0027), never in a queue of the
    /// webview's; once it reads again, the bus says how many it lost
    /// (`Lagged(n)`) and the feed sends a new snapshot instead of them.
    pub(crate) async fn run(&self, mut events: Receiver<EventEnvelope>) -> End {
        let mut in_flight = false;
        let mut missed = 0;
        loop {
            if let Err(end) = self.snapshot(missed, &mut in_flight).await {
                return end;
            }
            missed = match self.forward(&mut events, &mut in_flight).await {
                Ok(lagged) => lagged,
                Err(end) => return end,
            };
            // The events still held are older than the snapshot to come.
            events = events.resubscribe();
        }
    }

    /// Sends the core's state. The bus's `seq` is read first: an event up
    /// to it is in the state read after, and the HUD skips it when it
    /// comes (its `seq` is not past the snapshot's).
    async fn snapshot(&self, missed: u64, in_flight: &mut bool) -> Result<(), End> {
        self.ready(in_flight).await?;
        let seq = self.bus.last_seq();
        let ts_ms = self.bus.now_ms();
        let state = tokio::select! {
            biased;
            () = self.cancel.cancelled() => return Err(End::Cancelled),
            state = self.snapshots.snapshot() => state,
        };
        let state = state.map_err(|err| {
            tracing::error!(error = %format!("{err:#}"), "the HUD's feed cannot read the core's state");
            End::SnapshotFailed
        })?;
        if missed > 0 {
            tracing::warn!(
                missed,
                "the HUD fell behind the bus: its state is sent again"
            );
        }
        self.send(
            Feed::Snapshot {
                missed,
                seq,
                ts_ms,
                status: Box::new(state.status),
                session: state.session,
            },
            in_flight,
        )
    }

    /// Sends the bus's events in batches until the feed falls behind, and
    /// returns how many events it lost then.
    async fn forward(
        &self,
        events: &mut Receiver<EventEnvelope>,
        in_flight: &mut bool,
    ) -> Result<u64, End> {
        loop {
            self.ready(in_flight).await?;
            let first = tokio::select! {
                biased;
                () = self.cancel.cancelled() => return Err(End::Cancelled),
                first = events.recv() => first,
            };
            let mut batch = match first {
                Ok(envelope) => vec![envelope],
                Err(RecvError::Lagged(lost)) => return Ok(lost),
                Err(RecvError::Closed) => return Err(End::BusClosed),
            };
            // At most what the bus keeps: a batch never outgrows it.
            while batch.len() < EVENTS_KEPT {
                match events.try_recv() {
                    Ok(envelope) => batch.push(envelope),
                    // The batch is older than the snapshot to come: lost too.
                    Err(TryRecvError::Lagged(lost)) => return Ok(lost + batch.len() as u64),
                    Err(TryRecvError::Empty | TryRecvError::Closed) => break,
                }
            }
            self.send(Feed::Events { events: batch }, in_flight)?;
        }
    }

    /// Waits for the HUD to acknowledge the message in flight, if any.
    async fn ready(&self, in_flight: &mut bool) -> Result<(), End> {
        if *in_flight {
            tokio::select! {
                biased;
                () = self.cancel.cancelled() => return Err(End::Cancelled),
                () = self.acks.notified() => {}
            }
            *in_flight = false;
        }
        Ok(())
    }

    fn send(&self, feed: Feed, in_flight: &mut bool) -> Result<(), End> {
        // A cancel that raced the last wait: nothing more reaches the page.
        if self.cancel.is_cancelled() {
            return Err(End::Cancelled);
        }
        self.sink.send(feed).map_err(|_closed| End::SinkClosed)?;
        *in_flight = true;
        Ok(())
    }
}
