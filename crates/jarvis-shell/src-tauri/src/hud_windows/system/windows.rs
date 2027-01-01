//! Tells a window's page whether its window is seen. Microsoft
//! documents that `WebView2` « does not get window messages when the top
//! window is minimized or restored » and asks the host to set
//! `ICoreWebView2Controller::IsVisible` itself; wry 0.58.2 does not
//! (ADR-0247). A hidden page would keep drawing, against § 6.5 and ENF-02's
//! budgets. macOS and Linux tell the page its window is hidden on their own,
//! so nothing is done there.

use std::sync::Arc;

use parking_lot::Mutex;
use tauri::{PhysicalPosition, Position, Runtime, WebviewWindow};

use super::contract::HudSystem;

/// Windows' windows.
pub(super) struct SystemHud;

impl HudSystem for SystemHud {
    /// Whether the shell makes the main window fill the screen at start: no,
    /// `tauri.conf.json` does on Windows.
    const FILLS_AT_START: bool = false;

    /// Whether a window stays where it was put, hidden or resized: yes.
    const KEEPS_PLACES: bool = true;

    /// Stops or resumes the drawing of `window`'s page.
    ///
    /// `with_webview` runs its closure on the main thread: called from that
    /// thread, where the shell looks at its windows, it has run before this
    /// returns, so a refusal is known here. Called from another thread,
    /// it is queued and its outcome cannot be known yet.
    ///
    /// # Errors
    ///
    /// When the webview cannot be reached, or Windows refuses the change. The
    /// page then keeps drawing as it did, and the window's state is told again
    /// at the next look.
    #[expect(
        unsafe_code,
        reason = "WebView2's controller API is unsafe; this call only sets its visibility"
    )]
    fn set_visible<R: Runtime>(window: &WebviewWindow<R>, visible: bool) -> Result<(), String> {
        // The refusal, `None` when there was none or the closure has not run yet.
        let refused: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
        let reported = Arc::clone(&refused);
        window
            .with_webview(move |webview| {
                // Called on the main thread, where WebView2's controller lives.
                // SAFETY: `SetIsVisible` only writes the controller's visibility,
                // with a `bool` the binding turns into its `BOOL`.
                let result = unsafe { webview.controller().SetIsVisible(visible) };
                // Logged here too: asked from another thread, the caller has
                // returned before this runs.
                if let Err(err) = &result {
                    tracing::warn!(error = %err, "the page's visibility could not be set");
                }
                *reported.lock() = result.err().map(|err| err.to_string());
            })
            .map_err(|err| err.to_string())?;
        match refused.lock().take() {
            Some(message) => Err(message),
            // Asked from another thread: the change is on its way.
            None => Ok(()),
        }
    }

    /// `at` as `set_position` takes it.
    fn position(at: PhysicalPosition<i32>, _scale: f64) -> Position {
        at.into()
    }

    /// Makes `window` fill the screen that starts at `at`.
    fn fill_screen_at<R: Runtime>(
        window: &WebviewWindow<R>,
        at: PhysicalPosition<i32>,
        _scale: f64,
    ) -> tauri::Result<()> {
        window.set_fullscreen_on_monitor(at.cast())
    }

    /// Shows `window`'s frame or takes it away, with what goes with it: a window
    /// with a shadow and no frame keeps a border of one pixel and hidden offsets,
    /// and one that can be resized keeps edges the user could drag.
    fn set_frame<R: Runtime>(window: &WebviewWindow<R>, framed: bool) -> tauri::Result<()> {
        window.set_decorations(framed)?;
        window.set_shadow(framed)?;
        window.set_resizable(framed)
    }

    /// Whether an application places its own windows: always on Windows.
    fn places_windows() -> bool {
        true
    }
}
