//! What the HUD's windows need of a system, one implementation per system in
//! `system/`.

use tauri::{PhysicalPosition, Position, Runtime, WebviewWindow};

/// What differs between systems in the HUD's windows.
pub(super) trait HudSystem {
    /// Whether the shell makes the main window fill the screen at start,
    /// where `tauri.conf.json` does not.
    const FILLS_AT_START: bool;

    /// Whether a window stays where it was put.
    const KEEPS_PLACES: bool;

    /// Tells `window`'s page whether it is seen, where its webview does not
    /// learn it.
    ///
    /// # Errors
    ///
    /// When the page could not be told: it keeps drawing as it did.
    fn set_visible<R: Runtime>(window: &WebviewWindow<R>, visible: bool) -> Result<(), String>;

    /// `at`, on a screen of this `scale`, as `set_position` takes it.
    fn position(at: PhysicalPosition<i32>, scale: f64) -> Position;

    /// Makes `window` fill the screen that starts at `at`.
    fn fill_screen_at<R: Runtime>(
        window: &WebviewWindow<R>,
        at: PhysicalPosition<i32>,
        scale: f64,
    ) -> tauri::Result<()>;

    /// Shows `window`'s frame or takes it away, with what goes with it.
    fn set_frame<R: Runtime>(window: &WebviewWindow<R>, framed: bool) -> tauri::Result<()>;

    /// Whether an application places its own windows.
    fn places_windows() -> bool;
}
