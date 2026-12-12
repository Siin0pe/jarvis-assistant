//! Shows a start failure to the user where nobody reads stderr.
//!
//! A release build on Windows has no console (`windows_subsystem =
//! "windows"`): an error returned by `main` would go nowhere, and an error
//! before the logs exist would leave no trace at all. There, the error is
//! shown in a native message box. Elsewhere, `main` prints it to stderr.

#[cfg(unix)]
#[path = "start_failure/unix.rs"]
mod system;
#[cfg(windows)]
#[path = "start_failure/windows.rs"]
mod system;
#[cfg(test)]
#[path = "start_failure/tests.rs"]
mod tests;

pub use system::show_start_failure;

/// The message box's title.
pub const TITLE: &str = "Jarvis n'a pas pu démarrer";

/// What the box says: what the user can do, then the error itself.
///
/// The log has the message alone, which names a TOML file's line and column
/// but never its text (JAR-217); the box, which the user alone reads, also
/// gets the whole `toml` error so they can fix the faulty line.
#[must_use]
pub fn message(error: &anyhow::Error) -> String {
    let toml = error
        .downcast_ref::<jarvis_storage::StorageError>()
        .and_then(jarvis_storage::StorageError::toml_details);
    let advice = if toml.is_some() {
        "Corrige la ligne indiquée ci-dessous, puis relance Jarvis."
    } else {
        "Relance Jarvis. Si l'erreur revient, réinstalle-le."
    };
    let mut message = format!("{advice}\n\nDétail :\n{error:#}");
    if let Some(details) = toml {
        message.push_str("\n\n");
        message.push_str(&details.to_string());
    }
    message
}
