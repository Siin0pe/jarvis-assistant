//! macOS: the webview learns by itself that its window is hidden, so
//! nothing tells the page (ADR-0049).

use tauri::{PhysicalPosition, Position, Runtime, WebviewWindow};

use super::contract::HudSystem;

/// macOS's windows.
pub(super) struct SystemHud;

impl HudSystem for SystemHud {
    /// Whether the shell makes the main window fill the screen at start: yes,
    /// with `set_simple_fullscreen`, since `fullscreen: true` would open a Space
    /// of its own that hiding the window leaves black (`tauri.macos.conf.json`).
    const FILLS_AT_START: bool = true;

    /// Whether a window stays where it was put, hidden or resized: yes.
    const KEEPS_PLACES: bool = true;

    /// Does nothing: the page already knows whether its window is seen.
    fn set_visible<R: Runtime>(_window: &WebviewWindow<R>, _visible: bool) -> Result<(), String> {
        Ok(())
    }

    /// `at` as `set_position` takes it: tao gives a screen's position times that
    /// screen's `scale`, and divides one it is given by the scale of the screen the
    /// window is still on.
    fn position(at: PhysicalPosition<i32>, scale: f64) -> Position {
        at.to_logical::<f64>(scale).into()
    }

    /// Makes `window` fill the screen that starts at `at`: the full screen
    /// without a Space takes the screen the window is on, so it is moved there
    /// first, out of full screen.
    fn fill_screen_at<R: Runtime>(
        window: &WebviewWindow<R>,
        at: PhysicalPosition<i32>,
        scale: f64,
    ) -> tauri::Result<()> {
        window.set_simple_fullscreen(false)?;
        window.set_position(Self::position(at, scale))?;
        window.set_simple_fullscreen(true)
    }

    /// Shows `window`'s frame or takes it away, with its shadow.
    fn set_frame<R: Runtime>(window: &WebviewWindow<R>, framed: bool) -> tauri::Result<()> {
        window.set_decorations(framed)?;
        window.set_shadow(framed)
    }

    /// Whether an application places its own windows: always on macOS.
    fn places_windows() -> bool {
        true
    }
}
