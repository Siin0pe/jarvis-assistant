//! What the HUD's event feed needs from outside: where it sends its
//! messages (the webview's channel) and where it reads the core's state.

use async_trait::async_trait;
use jarvis_protocol::{CoreStatus, Feed, Session};

/// The webview end of a feed closed: the window or its page is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SinkClosed;

/// Where a feed sends its messages: the channel the HUD opened.
pub trait FeedSink: Send + Sync {
    /// Sends one message; never waits.
    ///
    /// # Errors
    ///
    /// [`SinkClosed`] when the webview end is gone: the feed stops.
    fn send(&self, feed: Feed) -> Result<(), SinkClosed>;
}

/// The core's state that a snapshot carries.
#[derive(Debug, Clone, PartialEq)]
pub struct CoreState {
    /// The answer to `status`.
    pub status: CoreStatus,
    /// The open conversation, `None` when the core has none.
    pub session: Option<Session>,
}

/// Reads the core's state, for a feed's snapshot.
#[async_trait]
pub trait Snapshots: Send + Sync {
    /// The core's state now.
    ///
    /// # Errors
    ///
    /// When the core cannot tell its state: the feed stops, since it could
    /// only go on with a gap.
    async fn snapshot(&self) -> anyhow::Result<CoreState>;
}
