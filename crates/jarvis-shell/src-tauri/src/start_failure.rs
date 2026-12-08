//! Shows a start failure to the user where nobody reads stderr.
//!
//! A release build on Windows has no console (`windows_subsystem =
//! "windows"`): an error returned by `main` would go nowhere, and an error
//! before the logs exist would leave no trace at all. There, the error is
//! shown in a native message box. Elsewhere, `main` prints it to stderr.

/// Shows `error`, the reason Jarvis could not start, in a native message
/// box on a release build for Windows; does nothing elsewhere, where `main`
/// prints it to stderr. Blocks until the user closes the box.
///
/// The log has the message alone, which names a TOML file's line and column
/// but never its text (JAR-217); the box, which the user alone reads, also
/// gets the whole `toml` error so they can fix the faulty line.
#[cfg(all(windows, not(debug_assertions)))]
pub fn show_start_failure(error: &anyhow::Error) {
    let mut message = format!("{error:#}");
    if let Some(details) = error
        .downcast_ref::<jarvis_storage::StorageError>()
        .and_then(jarvis_storage::StorageError::toml_details)
    {
        message.push_str("\n\n");
        message.push_str(&details.to_string());
    }
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("Jarvis could not start")
        .set_description(message)
        .show();
}

/// Shows `error`, the reason Jarvis could not start, in a native message
/// box on a release build for Windows; does nothing elsewhere, where `main`
/// prints it to stderr.
#[cfg(not(all(windows, not(debug_assertions))))]
pub fn show_start_failure(_error: &anyhow::Error) {}
