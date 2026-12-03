//! Jarvis Tauri shell. The IPC bridge to the core arrives with JAR-17.

/// Starts the Tauri application and blocks until the window is closed.
///
/// # Panics
///
/// Panics if Tauri fails to create the window or the webview.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
#[allow(
    clippy::expect_used,
    reason = "fatal startup failure, nothing to recover"
)]
pub fn run() {
    tauri::Builder::default()
        .run(tauri::generate_context!())
        .expect("failed to start the Tauri application");
}
