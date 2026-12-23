//! The system's recycle bin (ADR-0130), through `dua-trash`: the Shell's
//! `ITransferSource::RecycleItem` on Windows, the freedesktop trash on Linux,
//! `NSFileManager` on macOS. Each is asked to recycle and nothing else, and
//! fails where there is no bin (a network share, some USB keys). Never
//! `IFileOperation::DeleteItem`, which deletes for good what it cannot
//! recycle.

use std::path::{Path, PathBuf};

use dua_trash::trash;

use crate::error::FilesError;

/// Moves the folder `target` to the recycle bin; where it is there.
///
/// # Errors
///
/// [`FilesError::NoBin`] when the system refuses: nothing is deleted.
pub(crate) fn recycle(target: &Path) -> Result<PathBuf, FilesError> {
    trash(target)
        .map(|item| item.trashed_path)
        .map_err(|source| FilesError::NoBin {
            path: target.to_owned(),
            source,
        })
}
