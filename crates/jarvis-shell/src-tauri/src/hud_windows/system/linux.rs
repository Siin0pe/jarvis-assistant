//! Linux: the webview learns by itself that its window is hidden, so
//! nothing tells the page (JAR-196, ADR-0049).

use tauri::{Runtime, WebviewWindow};

/// Whether the shell makes the main window fill the screen at start: no, `tauri.conf.json` does.
pub(crate) const FILLS_AT_START: bool = false;

/// Does nothing: the page already knows whether its window is seen.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the same signature as the Windows call, which can be refused"
)]
pub(super) fn set_visible<R: Runtime>(
    _window: &WebviewWindow<R>,
    _visible: bool,
) -> Result<(), String> {
    Ok(())
}
