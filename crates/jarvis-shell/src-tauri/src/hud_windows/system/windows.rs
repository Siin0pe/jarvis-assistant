//! Tells a window's page whether its window is seen (JAR-196). Microsoft
//! documents that `WebView2` « does not get window messages when the top
//! window is minimized or restored » and asks the host to set
//! `ICoreWebView2Controller::IsVisible` itself; wry 0.58.2 does not
//! (ADR-0049). A hidden page would keep drawing, against § 6.5 and ENF-02's
//! budgets. macOS and Linux tell the page its window is hidden on their own,
//! so nothing is done there.

use std::sync::Arc;

use parking_lot::Mutex;
use tauri::{Runtime, WebviewWindow};

/// Whether the shell makes the main window fill the screen at start: no,
/// `tauri.conf.json` does on Windows.
pub(crate) const FILLS_AT_START: bool = false;

/// Stops or resumes the drawing of `window`'s page.
///
/// `with_webview` runs its closure on the main thread: called from that
/// thread, where the shell looks at its windows, it has run before this
/// returns, so a refusal is known here (JAR-243). Called from another thread,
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
pub(super) fn set_visible<R: Runtime>(
    window: &WebviewWindow<R>,
    visible: bool,
) -> Result<(), String> {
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
