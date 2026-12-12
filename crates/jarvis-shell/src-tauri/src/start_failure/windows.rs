//! Windows: a release build has no console, so the error goes to a native
//! message box; a debug build has one, and `main` prints it there.

/// Shows `error`, the reason Jarvis could not start, in a native message
/// box on a release build for Windows; does nothing elsewhere, where `main`
/// prints it to stderr. Blocks until the user closes the box.
#[cfg(not(debug_assertions))]
pub fn show_start_failure(error: &anyhow::Error) {
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(super::TITLE)
        .set_description(super::message(error))
        .show();
}

/// Does nothing in a debug build, which has a console: `main` prints the
/// error to stderr.
#[cfg(debug_assertions)]
pub fn show_start_failure(_error: &anyhow::Error) {}
