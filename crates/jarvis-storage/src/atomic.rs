//! A file replaced whole so that a crash never leaves it empty or cut: the
//! leaf every file of the data folder is written through, and the one file
//! the shell writes for the user (a pasted image, ADR-0126).

use std::io::{self, Write};
use std::path::Path;

use tempfile::NamedTempFile;

/// Replaces `path` with `bytes`, atomically. On Unix the new file is the
/// current user's alone (mode 600).
///
/// The bytes go to a temporary file with a unique name next to `path` (a
/// rename stays on one volume), flushed to the disk with `sync_all` so the
/// rename never exposes an empty or truncated file after a power loss, then
/// renamed over `path` (`persist`: `MoveFileExW` with
/// `MOVEFILE_REPLACE_EXISTING` on Windows). A temporary file that is not
/// persisted is deleted.
///
/// No test covers the power loss: it cannot be simulated in a unit test,
/// and the tools that test crash safety only run on Linux. The rename
/// itself is not written through, so a power loss right after a save can
/// bring back the previous file, complete.
///
/// # Errors
///
/// The folder or the file cannot be written; the previous file is kept.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|err| err.error)?;
    Ok(())
}
