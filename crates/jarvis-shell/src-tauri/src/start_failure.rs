//! Shows a start failure to the user where nobody reads stderr.
//!
//! A release build on Windows has no console (`windows_subsystem =
//! "windows"`): an error returned by `main` would go nowhere, and an error
//! before the logs exist would leave no trace at all. There, the error is
//! shown in a native message box. Elsewhere, `main` prints it to stderr.

/// Shows `error`, the reason Jarvis could not start, in a native message
/// box on a release build for Windows; does nothing elsewhere, where `main`
/// prints it to stderr. Blocks until the user closes the box.
#[cfg(all(windows, not(debug_assertions)))]
pub fn show_start_failure(error: &anyhow::Error) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Jarvis could not start")
        .set_description(format!("{error:#}"))
        .show();
}

/// Shows `error`, the reason Jarvis could not start, in a native message
/// box on a release build for Windows; does nothing elsewhere, where `main`
/// prints it to stderr.
#[cfg(not(all(windows, not(debug_assertions))))]
pub fn show_start_failure(_error: &anyhow::Error) {}
