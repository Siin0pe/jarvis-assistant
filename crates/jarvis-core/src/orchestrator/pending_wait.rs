//! A spoken wait announcement still active for the turn: its HUD notice and
//! the token that drops it from the voice queue if the step or the turn moves
//! on before playback begins (ADR-0118).

use jarvis_protocol::{NoticeId, NoticeLevel, ToolCallId};
use tokio_util::sync::{CancellationToken, DropGuard};

use super::turn_log::TurnLog;
use crate::events::Delivery;

/// However its wait ends, an announcement not yet playing is never said: the
/// guard cancels its token when the pending wait goes, so no way out of a
/// turn can forget it, and its fields still move out (no `Drop` of its own).
pub(super) struct PendingWait {
    pub(super) notice: NoticeId,
    /// Cancels the announcement's relevance token when dropped.
    pub(super) _cancel_on_drop: DropGuard,
    /// When the announcement came from a slow tool (`ToolSlow`) or one that
    /// waits for the user (`ToolAwaitsUser`), that call's id, so its
    /// `ToolResult` dismisses the announcement at once.
    pub(super) for_call: Option<ToolCallId>,
}

impl PendingWait {
    /// Shows `text`, never said aloud, while `for_call` waits for the user
    /// (`ToolAwaitsUser`).
    pub(super) fn shown(log: &TurnLog, text: String, for_call: Option<ToolCallId>) -> Self {
        let turn_id = Some(log.turn_id.clone());
        Self {
            notice: log
                .bus
                .notify_turn(turn_id, NoticeLevel::Info, text, Delivery::Shown),
            // Nothing was queued in the voice.
            _cancel_on_drop: CancellationToken::new().drop_guard(),
            for_call,
        }
    }
}

#[cfg(test)]
mod tests {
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
