//! A new file's rights on Windows, which has no Unix mode.

use std::path::Path;

use tempfile::NamedTempFile;

use super::contract::NewFile;

pub(super) struct SystemNewFile;

impl NewFile for SystemNewFile {
    /// A new file gets the rights `tempfile` gives it.
    fn temporary(folder: &Path) -> std::io::Result<NamedTempFile> {
        NamedTempFile::new_in(folder)
    }
}
