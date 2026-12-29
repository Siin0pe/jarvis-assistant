//! Linux: whether the session has an X server. Wayland gives no global
//! shortcut to an application. `global-hotkey` 0.8 speaks X11 only, and fails
//! silently without it: its X11 thread ends, and each registration still
//! returns `Ok`. Through XWayland, its shortcuts fire only while an X11
//! window has the focus, so they are not global either.

use std::ffi::OsStr;

use super::ports::SessionKeys;

/// Linux's session.
pub(super) struct SystemSession;

impl SessionKeys for SystemSession {
    /// A reason under Wayland or without an X server, none in an X11 session.
    fn unavailable() -> Option<&'static str> {
        reason(
            std::env::var_os("XDG_SESSION_TYPE").as_deref(),
            std::env::var_os("WAYLAND_DISPLAY").as_deref(),
            std::env::var_os("DISPLAY").as_deref(),
        )
    }
}

/// Wayland when the session says so (`XDG_SESSION_TYPE`, set by the login
/// manager) or a Wayland display is open (`WAYLAND_DISPLAY`, set by the
/// compositor); no X server without `DISPLAY` (a console, ssh).
fn reason(
    session_type: Option<&OsStr>,
    wayland_display: Option<&OsStr>,
    display: Option<&OsStr>,
) -> Option<&'static str> {
    let set = |value: Option<&OsStr>| value.is_some_and(|value| !value.is_empty());
    if session_type.is_some_and(|session| session.eq_ignore_ascii_case("wayland"))
        || set(wayland_display)
    {
        Some(WAYLAND)
    } else if set(display) {
        None
    } else {
        Some(NO_X_SERVER)
    }
}

const WAYLAND: &str = "a Wayland session gives no global shortcut to an application";
const NO_X_SERVER: &str = "no X server (DISPLAY is not set)";

#[cfg(test)]
mod tests {
    use super::{NO_X_SERVER, OsStr, WAYLAND, reason};

    fn os(value: &str) -> &OsStr {
        OsStr::new(value)
    }

    #[test]
    fn a_wayland_session_is_recognized() {
        let x = Some(os(":0"));
        assert_eq!(reason(Some(os("wayland")), None, x), Some(WAYLAND));
        assert_eq!(reason(Some(os("Wayland")), None, x), Some(WAYLAND));
        // A Wayland display counts, whatever the session says; XWayland
        // sets `DISPLAY` too.
        assert_eq!(reason(None, Some(os("wayland-0")), x), Some(WAYLAND));
        assert_eq!(
            reason(Some(os("x11")), Some(os("wayland-0")), x),
            Some(WAYLAND)
        );
    }

    #[test]
    fn an_x11_session_has_shortcuts() {
        assert_eq!(reason(Some(os("x11")), None, Some(os(":0"))), None);
        assert_eq!(reason(None, Some(os("")), Some(os(":1"))), None);
    }

    #[test]
    fn a_session_without_x_server_has_none() {
        assert_eq!(reason(Some(os("tty")), None, None), Some(NO_X_SERVER));
        assert_eq!(reason(None, None, Some(os(""))), Some(NO_X_SERVER));
    }
}
