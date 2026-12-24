//! Copying and verifying a move, and cleaning the folder it left behind.

use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use jarvis_protocol::{
    Bytes, ModelsFolderCopy, ModelsFolderError, ModelsFolderFailure, ModelsFolderProgress,
    ModelsPath,
};
use sha2::{Digest as _, Sha256};
use tokio_util::sync::CancellationToken;

use crate::space::FreeSpace;

use super::check::validate;
use super::io::{
    CHUNK_BYTES, Entry, LOCK_FILE, Tree, create_target, failure_io, folder, hash_file, inside,
    label, lock_source, remove_if_present, resolve_path, same_path, target, tree,
};

pub(super) fn copy(
    current: &Path,
    default: &Path,
    forbidden: &[PathBuf],
    free_space: &FreeSpace,
    chosen: Option<&str>,
    progress: &(dyn Fn(ModelsFolderProgress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<ModelsFolderCopy, ModelsFolderError> {
    if cancel.is_cancelled() {
        return Ok(ModelsFolderCopy::Cancelled);
    }
    let target = target(default, chosen)
        .map_err(|reason| ModelsFolderError::new(ModelsFolderFailure::Invalid, reason))?;
    let folder_name = label(&target);
    let exists = match fs::symlink_metadata(current) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(ModelsFolderError::new(
                ModelsFolderFailure::Symlink,
                format!("{} is a symbolic link", current.display()),
            ));
        }
        Ok(meta) if meta.is_dir() => true,
        Ok(_) => {
            return Err(folder(current, "the models folder is not a directory"));
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => false,
        Err(err) => return Err(failure_io(current, &err)),
    };
    if !exists {
        validate(
            current,
            &target,
            chosen.is_some(),
            forbidden,
            free_space,
            0,
            None,
        )?;
        if cancel.is_cancelled() {
            return Ok(ModelsFolderCopy::Cancelled);
        }
        create_target(&target)?;
        return Ok(ModelsFolderCopy::Moved {
            folder: folder_name,
            copied: false,
        });
    }
    let _lock = lock_source(current)?;
    let source = tree(current)?.ok_or_else(|| folder(current, "the models folder went away"))?;
    validate(
        current,
        &target,
        chosen.is_some(),
        forbidden,
        free_space,
        source.total,
        Some(&source),
    )?;
    if cancel.is_cancelled() {
        return Ok(ModelsFolderCopy::Cancelled);
    }
    create_target(&target)?;
    if !copy_entries(current, &target, &source, progress, cancel)? {
        return Ok(ModelsFolderCopy::Cancelled);
    }
    Ok(ModelsFolderCopy::Moved {
        folder: folder_name,
        copied: true,
    })
}

fn copy_entries(
    current: &Path,
    target: &Path,
    source: &Tree,
    progress: &(dyn Fn(ModelsFolderProgress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<bool, ModelsFolderError> {
    let mut done = 0_u64;
    let mut buffer = vec![0_u8; CHUNK_BYTES];
    for entry in &source.entries {
        if cancel.is_cancelled() {
            return Ok(false);
        }
        let from = current.join(&entry.relative);
        let to = target.join(&entry.relative);
        match existing_identical(&from, &to, entry.size, cancel)? {
            Existing::Same => {
                done = done.saturating_add(entry.size);
                progress(ModelsFolderProgress {
                    done_bytes: Bytes::new(done),
                    total_bytes: Bytes::new(source.total),
                });
                continue;
            }
            Existing::Cancelled => return Ok(false),
            Existing::Missing => {}
        }
        if cancel.is_cancelled() {
            return Ok(false);
        }
        let Some(next) = copy_one(
            entry,
            &from,
            &to,
            done,
            source.total,
            &mut buffer,
            progress,
            cancel,
        )?
        else {
            return Ok(false);
        };
        done = next;
    }
    Ok(true)
}

#[expect(
    clippy::too_many_arguments,
    reason = "the copy step carries the progress and cancellation for one file"
)]
fn copy_one(
    entry: &Entry,
    from: &Path,
    to: &Path,
    done: u64,
    total: u64,
    buffer: &mut [u8],
    progress: &(dyn Fn(ModelsFolderProgress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<Option<u64>, ModelsFolderError> {
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(|err| failure_io(parent, &err))?;
    }
    let mut input = File::open(from).map_err(|err| failure_io(from, &err))?;
    let mut part = tempfile::Builder::new()
        .prefix(".jarvis-models-")
        .suffix(".part")
        .tempfile_in(to.parent().unwrap_or_else(|| Path::new(".")))
        .map_err(|err| failure_io(to, &err))?;
    let mut hasher = Sha256::new();
    let mut written = 0_u64;
    loop {
        if cancel.is_cancelled() {
            return Ok(None);
        }
        let read = input.read(buffer).map_err(|err| failure_io(from, &err))?;
        if read == 0 {
            break;
        }
        let chunk = &buffer[..read];
        part.write_all(chunk).map_err(|err| failure_io(to, &err))?;
        hasher.update(chunk);
        written = written.saturating_add(u64::try_from(read).unwrap_or(u64::MAX));
        progress(ModelsFolderProgress {
            done_bytes: Bytes::new(done.saturating_add(written)),
            total_bytes: Bytes::new(total),
        });
    }
    if written != entry.size {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Verify,
            format!("{} changed while it was copied", from.display()),
        ));
    }
    if cancel.is_cancelled() {
        return Ok(None);
    }
    part.as_file()
        .sync_all()
        .map_err(|err| failure_io(to, &err))?;
    let copied = hash_file(part.path())?;
    let source_digest: [u8; 32] = hasher.finalize().into();
    if copied != source_digest {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Verify,
            format!("{} did not copy identically", from.display()),
        ));
    }
    if cancel.is_cancelled() {
        return Ok(None);
    }
    part.persist_noclobber(to).map_err(|err| {
        if err.error.kind() == io::ErrorKind::AlreadyExists {
            ModelsFolderError::new(
                ModelsFolderFailure::Conflict,
                format!("{} appeared meanwhile", to.display()),
            )
        } else {
            failure_io(to, &err.error)
        }
    })?;
    Ok(Some(done.saturating_add(entry.size)))
}

/// How an existing destination file compares with its source.
enum Existing {
    Missing,
    Same,
    Cancelled,
}

/// Whether `to` is already identical to `from`.
fn existing_identical(
    from: &Path,
    to: &Path,
    size: u64,
    cancel: &CancellationToken,
) -> Result<Existing, ModelsFolderError> {
    let meta = match fs::symlink_metadata(to) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Existing::Missing),
        Err(err) => return Err(failure_io(to, &err)),
    };
    if meta.file_type().is_symlink() {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Symlink,
            format!("{} is a symbolic link", to.display()),
        ));
    }
    if !meta.is_file() {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Conflict,
            format!("{} is not a file", to.display()),
        ));
    }
    if cancel.is_cancelled() {
        return Ok(Existing::Cancelled);
    }
    if meta.len() != size {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Conflict,
            format!("{} differs in size", to.display()),
        ));
    }
    let same = hash_file(from)? == hash_file(to)?;
    if cancel.is_cancelled() {
        return Ok(Existing::Cancelled);
    }
    if same {
        Ok(Existing::Same)
    } else {
        Err(ModelsFolderError::new(
            ModelsFolderFailure::Conflict,
            format!("{} differs", to.display()),
        ))
    }
}

pub(super) fn cleanup(current: &Path, previous: &str) -> Result<(), ModelsFolderError> {
    let models = ModelsPath::parse(previous)
        .map_err(|reason| ModelsFolderError::new(ModelsFolderFailure::Folder, reason))?;
    let previous = models.path();
    let canonical_current = resolve_path(current);
    let canonical_previous = resolve_path(previous);
    if same_path(&canonical_current, &canonical_previous) {
        return Ok(());
    }
    if inside(&canonical_previous, &canonical_current)
        || inside(&canonical_current, &canonical_previous)
    {
        return Err(folder(
            previous,
            "the previous models folder overlaps the current one",
        ));
    }
    let meta = match fs::symlink_metadata(previous) {
        Ok(meta) => meta,
        Err(err) => return Err(failure_io(previous, &err)),
    };
    if meta.file_type().is_symlink() {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Symlink,
            format!("{} is a symbolic link", previous.display()),
        ));
    }
    if !meta.is_dir() {
        return Err(folder(
            previous,
            "the previous models folder is not a directory",
        ));
    }
    let lock = lock_source(previous)?;
    let mut directories = vec![previous.to_path_buf()];
    let mut stack = vec![previous.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|err| failure_io(&dir, &err))?;
        for entry in entries {
            let entry = entry.map_err(|err| failure_io(&dir, &err))?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|err| failure_io(&path, &err))?;
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                directories.push(path.clone());
                stack.push(path);
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            let Ok(relative) = path.strip_prefix(previous) else {
                continue;
            };
            if relative == Path::new(LOCK_FILE) {
                continue;
            }
            let current_file = current.join(relative);
            let Ok(current_meta) = fs::symlink_metadata(&current_file) else {
                continue;
            };
            if !current_meta.is_file() || current_meta.len() != meta.len() {
                continue;
            }
            if hash_file(&path)? == hash_file(&current_file)? {
                remove_if_present(&path)?;
            }
        }
    }
    drop(lock);
    remove_if_present(&previous.join(LOCK_FILE))?;
    directories.sort_by_key(|dir| std::cmp::Reverse(dir.components().count()));
    for dir in directories {
        let empty = match fs::read_dir(&dir) {
            Ok(mut entries) => entries.next().is_none(),
            Err(err) => return Err(failure_io(&dir, &err)),
        };
        if empty {
            match fs::remove_dir(&dir) {
                Ok(()) => {}
                Err(err) if err.kind() == io::ErrorKind::NotFound => {}
                Err(err) => return Err(failure_io(&dir, &err)),
            }
        }
    }
    Ok(())
}
