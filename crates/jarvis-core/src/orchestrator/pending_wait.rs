//! A spoken wait announcement still active for the turn: its HUD notice and
//! the token that drops it from the voice queue if the step or the turn moves
//! on before playback begins (ADR-0118).

use jarvis_protocol::{NoticeId, ToolCallId};
use tokio_util::sync::DropGuard;

/// However its wait ends, an announcement not yet playing is never said: the
/// guard cancels its token when the pending wait goes, so no way out of a
/// turn can forget it, and its fields still move out (no `Drop` of its own).
pub(super) struct PendingWait {
    pub(super) notice: NoticeId,
    /// Cancels the announcement's relevance token when dropped.
    pub(super) _cancel_on_drop: DropGuard,
    /// When the announcement came from a slow tool (`ToolSlow`), that call's
    /// id so its `ToolResult` dismisses the announcement at once.
    pub(super) for_call: Option<ToolCallId>,
}

#[cfg(test)]
mod tests {
    use tokio_util::sync::CancellationToken;

    use super::*;

    #[test]
    fn dropping_a_pending_wait_cancels_its_announcement() {
        let still_relevant = CancellationToken::new();
        let pending = PendingWait {
            notice: NoticeId::new("wait"),
            _cancel_on_drop: still_relevant.clone().drop_guard(),
            for_call: None,
        };
        assert!(!still_relevant.is_cancelled());
        drop(pending);
        assert!(still_relevant.is_cancelled());
    }
}
