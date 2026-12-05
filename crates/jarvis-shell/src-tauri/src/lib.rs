//! Jarvis Tauri shell. The IPC bridge to the core arrives with JAR-17.

mod start_failure;

use jarvis_storage::{DataDir, LOG_FILES_KEPT, LogFiles};

pub use start_failure::show_start_failure;

/// Starts the logs, then the Tauri application, and returns its exit code
/// once the window is closed and the last log lines are written.
///
/// Once the logs are started, an error of the start is logged, and so is a
/// panic of any thread. The caller shows the returned error to the user
/// with [`show_start_failure`].
///
/// # Errors
///
/// Returns an error when the data folder cannot be found, when the logs
/// cannot be written (folder, file, or an unreadable `RUST_LOG`), or when
/// Tauri cannot build the application.
///
/// # Panics
///
/// Tauri creates the windows of its configuration and their webview in
/// `run_return`, and panics when it cannot (`Failed to setup app`). The
/// panic is logged, then unwinds out of this function.
pub fn run() -> anyhow::Result<i32> {
    let data = DataDir::resolve()?;
    let files = LogFiles::new(data.logs_dir(), LOG_FILES_KEPT)?;
    let logs = jarvis_storage::logs::init(&files)?;
    jarvis_storage::logs::log_panics();
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "jarvis started");

    let app = tauri::Builder::default()
        .build(tauri::generate_context!())
        .inspect_err(|err| tracing::error!(error = %err, "tauri failed to start"))?;
    // `run_return`, not `run`: `run` exits the process itself, before the
    // log writer could write its last lines.
    let code = app.run_return(|_, _| {});
    tracing::info!(code, "jarvis stopped");
    drop(logs);
    Ok(code)
}
