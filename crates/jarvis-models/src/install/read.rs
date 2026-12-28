//! What the destination folder already holds: the files in place and the
//! bytes a download still has to write.

use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use tokio_util::sync::CancellationToken;
use tracing::warn;

use crate::digest::{BLOCK_BYTES, Sha256Digest, hash_prefix};
use crate::error::{ModelsError, Result, io_error};
use crate::installed::file_to_download;
use crate::manifest::{Model, ModelFile};
use crate::record;
use crate::space::can_hard_link;

/// How a file on the disk compares with the manifest's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Match {
    Same,
    Differs,
    /// Cancelled while hashing: nothing is known about the file.
    Stopped,
}

/// What the destination folder gives of a file, without downloading it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LocalFile {
    /// In place and checked.
    Present,
    /// Linked or copied from a sibling model.
    Reused,
    Missing,
    /// Cancelled while hashing or copying.
    Stopped,
}

/// The bytes `model` still has to write: its files that are not in place,
/// less what a download already kept in the partial folder. A file already
/// in place is counted as present (its hash is checked later, which needs
/// no space), as is one a sibling model holds when the disk can link it
/// there; an archive counts twice, once downloaded and once unpacked.
pub(super) fn missing_bytes(dest: &Path, model: &Model, partial: &Path) -> Result<u64> {
    let dir = model.dir_in(dest);
    let mut links = None;
    let mut missing = 0_u64;
    for file in &model.files {
        let Some(download) = file_to_download(file, &dir, partial) else {
            continue;
        };
        let needed = match file.unpack {
            Some(_) => download.saturating_add(file.size),
            None if !holders(dest, &dir, file)?.is_empty()
                && *links.get_or_insert_with(|| can_hard_link(dest)) =>
            {
                0
            }
            None => download,
        };
        missing = missing.saturating_add(needed);
    }
    Ok(missing)
}

/// Whether `path` holds exactly `file`: same size, then same SHA-256.
pub(super) fn matches(path: &Path, file: &ModelFile, cancel: &CancellationToken) -> Result<Match> {
    let len = match fs::metadata(path) {
        Ok(meta) => meta.len(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Match::Differs),
        Err(source) => {
            return Err(ModelsError::Io {
                path: path.to_owned(),
                source,
            });
        }
    };
    if len != file.size {
        warn!(file = %file.name, "the installed file has another size, replacing it");
        return Ok(Match::Differs);
    }
    let Some(hasher) = hash_prefix(path, len, cancel).map_err(io_error(path))? else {
        return Ok(Match::Stopped);
    };
    if Sha256Digest::of(hasher) == file.sha256 {
        Ok(Match::Same)
    } else {
        warn!(file = %file.name, "the installed file is corrupted, replacing it");
        Ok(Match::Differs)
    }
}

/// The sibling model folders under `dest` whose record says they hold
/// `file`, without hashing it.
fn holders(dest: &Path, target_dir: &Path, file: &ModelFile) -> Result<Vec<PathBuf>> {
    let mut holders = Vec::new();
    for entry in fs::read_dir(dest).map_err(io_error(dest))? {
        let entry = entry.map_err(io_error(dest))?;
        let path = entry.path();
        if path == target_dir
            || entry.file_name().as_encoded_bytes().starts_with(b".")
            || !entry.file_type().map_err(io_error(&path))?.is_dir()
        {
            continue;
        }
        if record::holds(&path, file)? {
            holders.push(path);
        }
    }
    Ok(holders)
}

/// Installs `file` into `target_dir` from a sibling model folder under `dest`
/// that already holds the exact same file (matching record, size and SHA-256),
/// avoiding a duplicate download and duplicate disk storage via a hard link
/// (falling back to a crash-safe copy when hard links are unsupported).
///
/// Gives [`LocalFile::Reused`] when a verified sibling was linked or copied
/// and recorded, [`LocalFile::Missing`] when no sibling holds `file`.
pub(super) fn reuse_from_sibling(
    dest: &Path,
    target_dir: &Path,
    file: &ModelFile,
    cancel: &CancellationToken,
) -> Result<LocalFile> {
    for holder in holders(dest, target_dir, file)? {
        let source = holder.join(&file.name);
        match matches(&source, file, cancel)? {
            Match::Same => return place_from_sibling(&source, target_dir, file, cancel),
            Match::Differs => {}
            Match::Stopped => return Ok(LocalFile::Stopped),
        }
    }
    Ok(LocalFile::Missing)
}

fn place_from_sibling(
    source: &Path,
    target_dir: &Path,
    file: &ModelFile,
    cancel: &CancellationToken,
) -> Result<LocalFile> {
    fs::create_dir_all(target_dir).map_err(io_error(target_dir))?;
    let target = target_dir.join(&file.name);
    match fs::remove_file(&target) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(io_error(&target)(err)),
    }
    if fs::hard_link(source, &target).is_err() && !copy_atomic(source, target_dir, &target, cancel)?
    {
        return Ok(LocalFile::Stopped);
    }
    record::write(target_dir, file)?;
    Ok(LocalFile::Reused)
}

/// Copies `source` to `target` through a temporary file; `false` when
/// `cancel` fired, and nothing is left.
fn copy_atomic(
    source: &Path,
    target_dir: &Path,
    target: &Path,
    cancel: &CancellationToken,
) -> Result<bool> {
    let mut reader = fs::File::open(source).map_err(io_error(source))?;
    let mut tmp = tempfile::NamedTempFile::new_in(target_dir).map_err(io_error(target_dir))?;
    let mut buffer = vec![0_u8; BLOCK_BYTES];
    loop {
        if cancel.is_cancelled() {
            return Ok(false);
        }
        let read = match reader.read(&mut buffer) {
            Ok(0) => break,
            Ok(read) => read,
            // Read again, as `io::copy` does.
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(io_error(source)(err)),
        };
        tmp.write_all(&buffer[..read]).map_err(io_error(target))?;
    }
    tmp.as_file().sync_all().map_err(io_error(target))?;
    let kept = tmp
        .into_temp_path()
        .keep()
        .map_err(|err| io_error(target)(err.error))?;
    if let Err(err) = fs::rename(&kept, target) {
        if let Err(cleanup) = fs::remove_file(&kept) {
            warn!(error = %cleanup, path = %kept.display(), "temporary copy could not be removed");
        }
        return Err(io_error(target)(err));
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{CancellationToken, Match, ModelFile, Sha256Digest, fs, matches};

    #[test]
    fn a_stopped_check_is_neither_same_nor_different() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("m.bin");
        fs::write(&path, b"abc").unwrap();
        let file = ModelFile {
            name: "m.bin".to_owned(),
            url: "https://example.invalid/m.bin".to_owned(),
            size: 3,
            sha256: Sha256Digest::from([0; 32]),
            unpack: None,
        };
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert_eq!(matches(&path, &file, &cancel).unwrap(), Match::Stopped);
    }
}
