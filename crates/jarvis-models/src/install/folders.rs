//! The folders of an install: an archive unpacked beside the model and
//! swapped in, and the leftovers of a run killed mid-install.

use std::fs::{self, File};
use std::io;
use std::path::Path;

use tracing::warn;

use crate::digest::Sha256Digest;
use crate::error::{ModelsError, Result, io_error};
use crate::manifest::Unpack;
use crate::unpack;

/// In an unpacked model's folder, the SHA-256 of the archive it came from.
pub(super) const ARCHIVE_MARKER: &str = ".archive.sha256";
/// Prefix of the temporary folder an archive is unpacked into.
const STAGING_PREFIX: &str = ".unpack-";
/// Prefix of the temporary folder an old version is moved into.
const OLD_PREFIX: &str = ".old-";

/// Unpacks `archive` into a temporary folder, then swaps it with `dir`:
/// the old folder is moved aside, the new one renamed in, and only then is
/// the old one deleted. If the rename fails, the old folder is put back,
/// and the temporary folders are deleted when dropped.
pub(super) fn replace_with_archive(
    dest: &Path,
    dir: &Path,
    name: &str,
    archive: &Path,
    unpack: Unpack,
    sha256: Sha256Digest,
) -> Result<()> {
    let staging = temp_dir(dest, STAGING_PREFIX)?;
    match unpack {
        Unpack::TarBz2 => unpack::tar_bz2(name, archive, staging.path())?,
    }
    // Written last: a folder without it is never taken as installed.
    write_synced(&staging.path().join(ARCHIVE_MARKER), &sha256.to_string())?;

    let old = temp_dir(dest, OLD_PREFIX)?;
    let aside = old.path().join("model");
    let moved_aside = match fs::rename(dir, &aside) {
        Ok(()) => true,
        Err(err) if err.kind() == io::ErrorKind::NotFound => false,
        Err(source) => {
            return Err(ModelsError::Io {
                path: dir.to_owned(),
                source,
            });
        }
    };
    if let Err(source) = fs::rename(staging.path(), dir) {
        if moved_aside && let Err(err) = fs::rename(&aside, dir) {
            warn!(error = %err, "the old model folder could not be put back");
        }
        return Err(ModelsError::Io {
            path: dir.to_owned(),
            source,
        });
    }
    // `staging` is now `dir`: dropping it finds nothing to delete. `old`
    // deletes the old version.
    Ok(())
}

fn temp_dir(dest: &Path, prefix: &str) -> Result<tempfile::TempDir> {
    tempfile::Builder::new()
        .prefix(prefix)
        .tempdir_in(dest)
        .map_err(io_error(dest))
}

/// Deletes the temporary folders a run killed mid-install left in `dest`.
pub(super) fn remove_leftovers(dest: &Path) -> Result<()> {
    for entry in fs::read_dir(dest).map_err(io_error(dest))? {
        let entry = entry.map_err(io_error(dest))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with(STAGING_PREFIX) || name.starts_with(OLD_PREFIX) {
            let path = entry.path();
            if let Err(err) = fs::remove_dir_all(&path) {
                warn!(path = %path.display(), error = %err, "a leftover folder could not be deleted");
            }
        }
    }
    Ok(())
}

/// Writes `text` to a new file and flushes it to the disk.
fn write_synced(path: &Path, text: &str) -> Result<()> {
    use std::io::Write as _;
    let mut out = File::create(path).map_err(io_error(path))?;
    out.write_all(text.as_bytes()).map_err(io_error(path))?;
    out.sync_all().map_err(io_error(path))
}
