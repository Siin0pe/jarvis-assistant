//! Jarvis Tauri shell. The IPC bridge to the core arrives with JAR-17.

use jarvis_storage::{DataDir, LOG_FILES_KEPT, LogFiles};

/// Starts the logs, then the Tauri application, and returns its exit code
/// once the window is closed and the last log lines are written.
///
/// # Errors
///
/// Returns an error when the data folder cannot be found, when the logs
/// cannot be written (folder, file, or an unreadable `RUST_LOG`), or when
/// Tauri fails to create the window or the webview.
pub fn run() -> anyhow::Result<i32> {
    let data = DataDir::resolve()?;
    let files = LogFiles::new(data.logs_dir(), LOG_FILES_KEPT)?;
    let logs = jarvis_storage::logs::init(&files)?;
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "jarvis started");

    let app = tauri::Builder::default().build(tauri::generate_context!())?;
    // `run_return`, not `run`: `run` exits the process itself, before the
    // log writer could write its last lines.
    let code = app.run_return(|_, _| {});
    tracing::info!(code, "jarvis stopped");
    drop(logs);
    Ok(code)
}
