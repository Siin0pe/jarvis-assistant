//! Linux: whether the session runs Wayland, which gives no global shortcut
//! to an application. `global-hotkey` 0.8 speaks X11 only, and fails
//! silently without it: its X11 thread ends, and each registration still
//! returns `Ok`. Through XWayland, its shortcuts fire only while an X11
//! window has the focus, so they are not global either.

use std::ffi::OsStr;

/// Why this session has no global shortcut: it runs Wayland. `None` in an
/// X11 session.
pub(super) fn unavailable() -> Option<&'static str> {
    is_wayland(
        std::env::var_os("XDG_SESSION_TYPE").as_deref(),
        std::env::var_os("WAYLAND_DISPLAY").as_deref(),
    )
    .then_some("a Wayland session gives no global shortcut to an application")
}

/// Wayland when the session says so (`XDG_SESSION_TYPE`, set by the login
/// manager) or a Wayland display is open (`WAYLAND_DISPLAY`, set by the
/// compositor).
fn is_wayland(session_type: Option<&OsStr>, wayland_display: Option<&OsStr>) -> bool {
    session_type.is_some_and(|session| session.eq_ignore_ascii_case("wayland"))
        || wayland_display.is_some_and(|display| !display.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(value: &str) -> &OsStr {
        OsStr::new(value)
    }

    #[test]
    fn a_wayland_session_is_recognized() {
        assert!(is_wayland(Some(os("wayland")), None));
        assert!(is_wayland(Some(os("Wayland")), None));
        assert!(is_wayland(None, Some(os("wayland-0"))));
        // A Wayland display counts, whatever the session says.
        assert!(is_wayland(Some(os("x11")), Some(os("wayland-0"))));
    }

    #[test]
    fn an_x11_session_is_not_wayland() {
        assert!(!is_wayland(Some(os("x11")), None));
        assert!(!is_wayland(None, None));
        assert!(!is_wayland(Some(os("tty")), Some(os(""))));
    }
}
