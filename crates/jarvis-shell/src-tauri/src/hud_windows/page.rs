//! Tells a window's page whether its window is seen (JAR-196). Microsoft
//! documents that `WebView2` « does not get window messages when the top
//! window is minimized or restored » and asks the host to set
//! `ICoreWebView2Controller::IsVisible` itself; wry 0.58.2 does not
//! (ADR-0049). A hidden page would keep drawing, against § 6.5 and ENF-02's
//! budgets. macOS and Linux tell the page its window is hidden on their own,
//! so nothing is done there.

use tauri::{Runtime, WebviewWindow};

/// Stops or resumes the drawing of `window`'s page.
///
/// # Errors
///
/// When the webview cannot be reached, or Windows refuses the change.
#[expect(
    unsafe_code,
    reason = "WebView2's controller API is unsafe; this call only sets its visibility"
)]
pub(super) fn set_visible<R: Runtime>(
    window: &WebviewWindow<R>,
    visible: bool,
) -> tauri::Result<()> {
    window.with_webview(move |webview| {
        // Called on the main thread, where WebView2's controller lives.
        // SAFETY: `SetIsVisible` only writes the controller's visibility,
        // with a `bool` the binding turns into its `BOOL`.
        if let Err(err) = unsafe { webview.controller().SetIsVisible(visible) } {
            tracing::warn!(error = %err, "the page's visibility could not be set");
        }
    })
}
