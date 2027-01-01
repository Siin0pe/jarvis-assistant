//! A new file's rights on the systems that do not have a Unix mode.

use std::path::Path;

use tempfile::NamedTempFile;

/// A new file gets the rights `tempfile` gives a new file on this system.
pub(super) fn temporary(folder: &Path) -> std::io::Result<NamedTempFile> {
    NamedTempFile::new_in(folder)
}
