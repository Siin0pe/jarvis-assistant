//! The system's recycle bin (ADR-0239), through `dua-trash`: the Shell's
//! `ITransferSource::RecycleItem` on Windows, the freedesktop trash on Linux,
//! `NSFileManager` on macOS. Each is asked to recycle and nothing else, and
//! should fail where there is no bin (a network share, some USB keys): what
//! Windows does with a bin turned off or too small is not documented. Never
//! `IFileOperation::DeleteItem`, which deletes for good what it cannot
//! recycle.

use std::io;
use std::path::{Path, PathBuf};

use dua_trash::trash;

use crate::error::FilesError;

/// Where a folder or a file is once the system was asked to recycle it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Recycled {
    /// In the bin, at this path, seen there.
    InBin(PathBuf),
    /// No longer in its place, and not seen in the bin.
    Unseen,
}

/// Moves `target`, a folder or a file, to the recycle bin; where it is then.
///
/// # Errors
///
/// [`FilesError::NoBin`] when `target` is still there.
pub(crate) fn recycle(target: &Path) -> Result<Recycled, FilesError> {
    outcome(target, trash(target).map(|item| item.trashed_path))
}

/// What became of `target`, read on the disk rather than in the system's
/// answer: on Windows, `dua-trash` fails too when the folder is recycled but
/// its new path cannot be read, and what a bin turned off or too small does
/// is not documented.
pub(crate) fn outcome(target: &Path, answer: io::Result<PathBuf>) -> Result<Recycled, FilesError> {
    let there = |path: &Path| path.symlink_metadata().is_ok();
    match answer {
        Ok(binned) if there(&binned) => Ok(Recycled::InBin(binned)),
        answer if there(target) => Err(FilesError::NoBin {
            // A copy: the outcome owns its path.
            path: target.to_owned(),
            source: answer
                .err()
                .unwrap_or_else(|| io::Error::other("it did not move")),
        }),
        Ok(_) | Err(_) => Ok(Recycled::Unseen),
    }
}
