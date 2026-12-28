//! The free space of the disk a download goes to (ADR-0071): the
//! installer refuses a model that cannot fit before it fetches a byte,
//! rather than fail after gigabytes with a disk full.

use std::path::Path;
use std::sync::Arc;

use fs4::available_space;

use crate::leftovers::{PART_PREFIX, PART_SUFFIX};

/// Bytes kept free beyond what a model still needs: the records, the
/// partial folder's bookkeeping, and what the system and the other programs
/// write meanwhile. Proposed; a download that leaves the disk
/// with less than this is refused.
pub const RESERVE: u64 = 256 * 1024 * 1024;

/// Tells the bytes available to the user on the disk that holds a folder,
/// or `None` when it cannot tell. The system's by default
/// ([`system_free_space`]); tests give a fake one.
pub type FreeSpace = Arc<dyn Fn(&Path) -> Option<u64> + Send + Sync>;

/// The bytes available to the user on the file system that holds `path`,
/// as the system reports them through `fs4` (`statvfs` on Unix; on Windows
/// the volume of the path, mounted folders included, then
/// `GetDiskFreeSpaceExW`, which honours the user's quota); `None` when the
/// system cannot tell, the path missing included.
///
/// Blocking: it asks the system, so an async caller runs it on a blocking
/// thread (the installer does).
#[must_use]
pub fn system_free_space(path: &Path) -> Option<u64> {
    match available_space(path) {
        Ok(free) => Some(free),
        Err(error) => {
            tracing::debug!(%error, "the free space of the models' disk is unknown");
            None
        }
    }
}

/// Whether the file system of `folder` makes hard links, tried with two
/// empty temporary files, deleted at once; they stay if Jarvis is killed
/// meanwhile and `folder` is above the models folder. `false` when it cannot
/// tell, so the room for a copy is asked for.
///
/// Blocking: it writes in `folder`.
#[must_use]
pub(crate) fn can_hard_link(folder: &Path) -> bool {
    let mut named = tempfile::Builder::new();
    named.prefix(PART_PREFIX).suffix(PART_SUFFIX);
    let linked = named.tempfile_in(folder).and_then(|file| {
        named
            .make_in(folder, |link| std::fs::hard_link(file.path(), link))
            .map(drop)
    });
    if let Err(error) = &linked {
        tracing::debug!(%error, "the models' disk takes no hard link");
    }
    linked.is_ok()
}

#[cfg(test)]
mod tests {
    use super::system_free_space;

    #[test]
    fn the_system_reports_the_free_space_of_a_folder_that_exists() {
        let dir = tempfile::tempdir().unwrap();
        let free = system_free_space(dir.path()).expect("the disk of a temporary folder");
        assert!(free > 0);
    }
}
