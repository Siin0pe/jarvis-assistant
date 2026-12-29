//! Linux: the webview learns by itself that its window is hidden, so
//! nothing tells the page (ADR-0049).

use std::ffi::OsStr;

use tauri::{PhysicalPosition, Position, Runtime, WebviewWindow};

use super::contract::HudSystem;

/// Linux's windows.
pub(super) struct SystemHud;

impl HudSystem for SystemHud {
    /// Whether the shell makes the main window fill the screen at start: no, `tauri.conf.json` does.
    const FILLS_AT_START: bool = false;

    /// Whether a window stays where it was put: no. The window manager places a
    /// window anew at each show unless it was moved while hidden, and the page
    /// that grows the orb's window from its corner can read a position older than
    /// GTK's last `configure` event (tao 0.38).
    const KEEPS_PLACES: bool = false;

    /// Does nothing: the page already knows whether its window is seen.
    fn set_visible<R: Runtime>(_window: &WebviewWindow<R>, _visible: bool) -> Result<(), String> {
        Ok(())
    }

    /// `at` as `set_position` takes it.
    fn position(at: PhysicalPosition<i32>, _scale: f64) -> Position {
        at.into()
    }

    /// Makes `window` fill the screen that starts at `at`; under Wayland, the one
    /// the system put it on.
    fn fill_screen_at<R: Runtime>(
        window: &WebviewWindow<R>,
        at: PhysicalPosition<i32>,
        _scale: f64,
    ) -> tauri::Result<()> {
        if Self::places_windows() {
            window.set_fullscreen_on_monitor(at.cast())
        } else {
            window.set_simple_fullscreen(true)
        }
    }

    /// Shows `window`'s frame or takes it away, with its shadow. GTK gives a window that
    /// cannot be resized its natural size, so it stays resizable.
    fn set_frame<R: Runtime>(window: &WebviewWindow<R>, framed: bool) -> tauri::Result<()> {
        window.set_decorations(framed)?;
        window.set_shadow(framed)
    }

    /// Whether an application places its own windows: under X11, never under
    /// Wayland (ADR-0044). GDK opens the session's Wayland display unless
    /// `GDK_BACKEND` asks for X11 first.
    fn places_windows() -> bool {
        !on_wayland(
            std::env::var_os("GDK_BACKEND").as_deref(),
            std::env::var_os("XDG_SESSION_TYPE").as_deref(),
            std::env::var_os("WAYLAND_DISPLAY").as_deref(),
        )
    }
}

fn on_wayland(
    backend: Option<&OsStr>,
    session_type: Option<&OsStr>,
    wayland_display: Option<&OsStr>,
) -> bool {
    let x11_first = backend
        .and_then(OsStr::to_str)
        .is_some_and(|backends| backends.split(',').next() == Some("x11"));
    !x11_first
        && (session_type.is_some_and(|session| session.eq_ignore_ascii_case("wayland"))
            || wayland_display.is_some_and(|display| !display.is_empty()))
}

#[cfg(test)]
mod tests {
    use super::{OsStr, on_wayland};

    #[test]
    fn only_a_wayland_session_places_the_windows_itself() {
        let on = |backend: Option<&str>, session: Option<&str>, display: Option<&str>| {
            on_wayland(
                backend.map(OsStr::new),
                session.map(OsStr::new),
                display.map(OsStr::new),
            )
        };
        assert!(on(None, Some("wayland"), None));
        assert!(on(None, None, Some("wayland-0")));
        assert!(on(Some("wayland,x11"), Some("wayland"), None));
        assert!(!on(Some("x11"), Some("wayland"), Some("wayland-0")));
        assert!(!on(None, Some("x11"), Some("")));
        assert!(!on(None, None, None));
    }
}
