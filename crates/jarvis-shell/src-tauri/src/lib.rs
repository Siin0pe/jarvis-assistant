//! Jarvis Tauri shell. The IPC bridge to the core arrives with JAR-17.

/// Starts the Tauri application and blocks until the window is closed.
///
/// # Errors
///
/// Returns the [`tauri::Error`] when Tauri fails to create the window or the
/// webview.
pub fn run() -> tauri::Result<()> {
    tauri::Builder::default().run(tauri::generate_context!())
}
