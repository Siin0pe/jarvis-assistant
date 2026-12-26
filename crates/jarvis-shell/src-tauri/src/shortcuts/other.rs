//! Windows and macOS: every session has global shortcuts.

use super::contract::SessionKeys;

/// A session that is not Linux's.
pub(super) struct SystemSession;

impl SessionKeys for SystemSession {
    fn unavailable() -> Option<&'static str> {
        None
    }
}
