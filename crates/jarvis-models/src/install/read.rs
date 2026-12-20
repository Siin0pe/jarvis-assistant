//! What the destination folder already holds: the files in place and the
//! bytes a download still has to write.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use tracing::warn;

use crate::digest::{Sha256Digest, hash_prefix};
use crate::error::{ModelsError, Result, io_error};
use crate::manifest::{Model, ModelFile};
use crate::record;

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

/// Installs `file` into `target_dir` from a sibling model folder under `dest`
/// that already holds the exact same file (matching record, size and SHA-256),
/// avoiding a duplicate download and duplicate disk storage via a hard link
/// (falling back to a crash-safe copy when hard links are unsupported).
///
/// Returns `Ok(true)` when a verified sibling was linked or copied and
/// recorded, or `Ok(false)` when no sibling holds `file`.
pub(super) fn reuse_from_sibling(dest: &Path, target_dir: &Path, file: &ModelFile) -> Result<bool> {
    let entries = fs::read_dir(dest).map_err(io_error(dest))?;
    for entry in entries {
        let entry = entry.map_err(io_error(dest))?;
        let path = entry.path();
        if path == target_dir
            || entry.file_name().as_encoded_bytes().starts_with(b".")
            || !entry.file_type().map_err(io_error(&path))?.is_dir()
        {
            continue;
        }
        if !record::holds(&path, file)? {
            continue;
        }
        let source = path.join(&file.name);
        if !matches(&source, file)? {
            continue;
        }
        place_from_sibling(&source, target_dir, file)?;
        return Ok(true);
    }
    Ok(false)
}

fn place_from_sibling(source: &Path, target_dir: &Path, file: &ModelFile) -> Result<()> {
    fs::create_dir_all(target_dir).map_err(io_error(target_dir))?;
    let target = target_dir.join(&file.name);
    match fs::remove_file(&target) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(io_error(&target)(err)),
    }
    if fs::hard_link(source, &target).is_err() {
        copy_atomic(source, target_dir, &target)?;
    }
    record::write(target_dir, file)
}

fn copy_atomic(source: &Path, target_dir: &Path, target: &Path) -> Result<()> {
    let mut reader = fs::File::open(source).map_err(io_error(source))?;
    let mut tmp = tempfile::NamedTempFile::new_in(target_dir).map_err(io_error(target_dir))?;
    io::copy(&mut reader, &mut tmp).map_err(io_error(target))?;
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
    Ok(())
}
