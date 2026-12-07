//! The record of a file checked against the manifest: `.<name>.sha256`
//! beside it, holding the SHA-256 it was checked with (JAR-37). A start of
//! Jarvis reads it instead of hashing the file again (a language model is
//! about 13 GB), so a model is downloaded again only when its SHA-256 in
//! `models.lock` changes (spec §6.8).
//!
//! The record trusts the file: a file of the right size damaged after it
//! was checked passes until an install checks it again.

use std::fs;
use std::io;
#[cfg(feature = "download")]
use std::io::Write as _;
use std::path::{Path, PathBuf};

use crate::digest::Sha256Digest;
use crate::error::{Result, io_error};
use crate::manifest::ModelFile;

/// Start of a record's temporary file, in its model's folder.
#[cfg(feature = "download")]
const TEMP_PREFIX: &str = ".record-";

/// Where the record of `file` sits, in its model's folder `dir`.
fn path(dir: &Path, file: &ModelFile) -> PathBuf {
    dir.join(format!(".{}.sha256", file.name))
}

/// Whether `file` is in `dir`, of its size, with a record of its SHA-256.
///
/// # Errors
///
/// When the file or its record exists but cannot be read.
pub(crate) fn holds(dir: &Path, file: &ModelFile) -> Result<bool> {
    let target = dir.join(&file.name);
    let len = match fs::metadata(&target) {
        Ok(meta) => meta.len(),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(source) => return Err(io_error(&target)(source)),
    };
    if len != file.size {
        return Ok(false);
    }
    names(&path(dir, file), &file.sha256)
}

/// Whether the digest file at `record` (a record, or an unpacked archive's
/// marker) names `sha256`; `false` when it is missing.
///
/// # Errors
///
/// When it exists but cannot be read.
pub(crate) fn names(record: &Path, sha256: &Sha256Digest) -> Result<bool> {
    match fs::read_to_string(record) {
        Ok(text) => Ok(text.trim() == sha256.to_string()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(source) => Err(io_error(record)(source)),
    }
}

/// Records that `file`, in `dir`, was checked: written to a temporary
/// file, flushed, then renamed, so a power loss leaves the old record or
/// the new one.
///
/// # Errors
///
/// When the record cannot be written.
#[cfg(feature = "download")]
pub(crate) fn write(dir: &Path, file: &ModelFile) -> Result<()> {
    let record = path(dir, file);
    let mut out = tempfile::Builder::new()
        .prefix(TEMP_PREFIX)
        .tempfile_in(dir)
        .map_err(io_error(dir))?;
    out.write_all(file.sha256.to_string().as_bytes())
        .map_err(io_error(&record))?;
    out.as_file().sync_all().map_err(io_error(&record))?;
    out.persist(&record)
        .map_err(|err| io_error(&record)(err.error))?;
    Ok(())
}

/// Removes the record of `file` before the file is replaced: a crash
/// between the two leaves no record of a file that changed.
///
/// # Errors
///
/// When the record exists and cannot be removed.
#[cfg(feature = "download")]
pub(crate) fn remove(dir: &Path, file: &ModelFile) -> Result<()> {
    let record = path(dir, file);
    match fs::remove_file(&record) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(io_error(&record)(source)),
    }
}

/// Removes the temporary records a crash left in `dir`, if it exists.
///
/// # Errors
///
/// When `dir` or one of them cannot be read or removed.
#[cfg(feature = "download")]
pub(crate) fn clean(dir: &Path) -> Result<()> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(source) => return Err(io_error(dir)(source)),
    };
    for entry in entries {
        let entry = entry.map_err(io_error(dir))?;
        if entry.file_name().to_string_lossy().starts_with(TEMP_PREFIX) {
            let path = entry.path();
            fs::remove_file(&path).map_err(io_error(&path))?;
        }
    }
    Ok(())
}
