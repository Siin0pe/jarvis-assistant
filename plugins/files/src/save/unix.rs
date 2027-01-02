//! A new file's rights on Unix: any program's new file gets them, not the
//! owner-only ones of a temporary file.

use std::fs;
use std::path::Path;

use tempfile::NamedTempFile;

use super::contract::NewFile;

pub(super) struct SystemNewFile;

impl NewFile for SystemNewFile {
    /// A new file gets the rights any program's new file gets, not the
    /// owner-only ones of a temporary file.
    fn temporary(folder: &Path) -> std::io::Result<NamedTempFile> {
        use std::os::unix::fs::PermissionsExt as _;
        // The process's umask still applies.
        tempfile::Builder::new()
            .permissions(fs::Permissions::from_mode(0o666))
            .tempfile_in(folder)
    }
}
