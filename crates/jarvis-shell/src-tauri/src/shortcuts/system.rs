//! Whether the session gives global shortcuts: this system's struct (`linux`,
//! which needs an X11 session, or `other`, which always has them) behind
//! `SessionKeys`. A leaf beside `plugin`, which asks it, so that `plugin`
//! never imports its parent (docs/rules/code.md, « Split by dependency too »).

use super::ports::SessionKeys;

#[cfg(target_os = "linux")]
use super::linux::SystemSession;
#[cfg(not(target_os = "linux"))]
use super::other::SystemSession;

/// Why this session has no global shortcut, `None` when it has them.
pub(super) fn unavailable() -> Option<&'static str> {
    SystemSession::unavailable()
}
