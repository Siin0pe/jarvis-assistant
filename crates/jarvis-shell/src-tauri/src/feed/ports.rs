//! What the HUD's event feed needs from outside: where it sends its
//! messages (the webview's channel) and where it reads the core's state.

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
    /// The bus's last `seq` read with the conversation: its turns hold
    /// every event up to it, and none after it.
    pub seq: u64,
    /// The open conversation, `None` while it has no turn.
    pub session: Option<Session>,
    /// The answer to `status`, read after `seq`: it holds every event up
    /// to it, and maybe some after, which change it to what they set.
    pub status: CoreStatus,
}

/// Reads the core's state, for a feed's snapshot. Never fails: the open
/// conversation and `status` are kept in memory.
pub trait Snapshots: Send + Sync {
    /// The core's state now.
    fn snapshot(&self) -> CoreState;
}
