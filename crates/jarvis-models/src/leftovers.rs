//! The temporary files of a models folder move, `.jarvis-models-*.part`:
//! their name, and those a killed move left behind. A leaf: it imports no
//! sibling.

use std::ffi::OsStr;
use std::fs::{self, DirEntry};
use std::io;
use std::path::Path;

use tracing::warn;

/// Start of a temporary file's name.
pub(crate) const PART_PREFIX: &str = ".jarvis-models-";
/// End of a temporary file's name.
pub(crate) const PART_SUFFIX: &str = ".part";

/// Whether `name` is a move's temporary file.
pub(crate) fn is_part(name: &OsStr) -> bool {
    name.to_str()
        .is_some_and(|name| name.starts_with(PART_PREFIX) && name.ends_with(PART_SUFFIX))
}

/// Deletes the temporary files under `root`. One that cannot be deleted only
/// costs its space: it is logged and left. The caller holds the folder's
/// lock, or checked it as a move's destination.
pub(crate) fn remove(root: &Path) {
    each_part(root, &mut |part| {
        let path = part.path();
        if let Err(error) = fs::remove_file(&path) {
            warn!(path = %path.display(), %error, "a temporary file could not be deleted");
        }
    });
}

/// The bytes the temporary files under `root` take.
pub(crate) fn size(root: &Path) -> u64 {
    let mut total = 0_u64;
    each_part(root, &mut |part| match part.metadata() {
        Ok(meta) => total = total.saturating_add(meta.len()),
        Err(error) => warn!(%error, "a temporary file could not be measured"),
    });
    total
}

/// Calls `found` on each temporary file under `root`, a plain file only. No
/// link or junction is followed, `root` included.
fn each_part(root: &Path, found: &mut dyn FnMut(&DirEntry)) {
    if !fs::symlink_metadata(root).is_ok_and(|meta| meta.is_dir()) {
        return;
    }
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let listed = fs::read_dir(&dir).and_then(|entries| {
            for entry in entries {
                let entry = entry?;
                // Not followed: a link is neither a folder nor a file here.
                let kind = entry.file_type()?;
                if kind.is_dir() {
                    stack.push(entry.path());
                } else if kind.is_file() && is_part(&entry.file_name()) {
                    found(&entry);
                }
            }
            Ok::<(), io::Error>(())
        });
        if let Err(error) = listed {
            warn!(path = %dir.display(), %error, "temporary files could not be looked for");
        }
    }
}
