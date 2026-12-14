//! A written document opened with the program the system gives its type.

use open::that_detached;

/// Opens `path` with the system's default program for it, without waiting
/// for the program to close.
///
/// # Errors
///
/// The system's error when no program could be started for the file.
pub(crate) fn open(path: &str) -> std::io::Result<()> {
    that_detached(path)
}
