//! What the destination folder already holds: the files in place and the
//! bytes a download still has to write.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tracing::warn;

use crate::digest::{Sha256Digest, hash_prefix};
use crate::error::{ModelsError, Result, io_error};
use crate::manifest::{Model, ModelFile};

/// The bytes `model` still has to write: its files that are not in place,
/// less what a download already kept in the partial folder. A file already
/// in place is counted as present (its hash is checked later, which needs
/// no space); an archive counts twice, once downloaded and once unpacked.
pub(super) fn missing_bytes(model: &Model, dir: &Path, partial: &Path) -> u64 {
    let len = |path: PathBuf| fs::metadata(path).map_or(0, |meta| meta.len());
    model
        .files
        .iter()
        .map(|file| {
            let in_place = match file.unpack {
                Some(_) => fs::read_to_string(dir.join(crate::installed::ARCHIVE_MARKER))
                    .is_ok_and(|text| text.trim() == file.sha256.to_string()),
                None => len(dir.join(&file.name)) == file.size,
            };
            if in_place {
                return 0;
            }
            let kept = len(partial.join(format!("{}.part", file.name))).min(file.size);
            let download = file.size - kept;
            match file.unpack {
                Some(_) => download.saturating_add(file.size),
                None => download,
            }
        })
        .fold(0, u64::saturating_add)
}

/// Whether `path` holds exactly `file`: same size, then same SHA-256.
pub(super) fn matches(path: &Path, file: &ModelFile) -> Result<bool> {
    let len = match fs::metadata(path) {
        Ok(meta) => meta.len(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(source) => {
            return Err(ModelsError::Io {
                path: path.to_owned(),
                source,
            });
        }
    };
    if len != file.size {
        warn!(file = %file.name, "the installed file has another size, replacing it");
        return Ok(false);
    }
    let actual = Sha256Digest::of(hash_prefix(path, len).map_err(io_error(path))?);
    if actual != file.sha256 {
        warn!(file = %file.name, "the installed file is corrupted, replacing it");
    }
    Ok(actual == file.sha256)
}
