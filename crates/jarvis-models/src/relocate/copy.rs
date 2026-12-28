//! Copying and verifying a move, and cleaning the folder it left behind.

use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};

use jarvis_protocol::{
    Bytes, ModelsFolderCopy, ModelsFolderError, ModelsFolderFailure, ModelsFolderProgress,
    PreviousModelsFolder,
};
use sha2::{Digest as _, Sha256};
use tokio_util::sync::CancellationToken;

use crate::digest::{BLOCK_BYTES, Sha256Digest};
use crate::leftovers::{self, PART_PREFIX, PART_SUFFIX};
use crate::space::FreeSpace;

use super::check::{keeps_links, validate};
use super::folders::{
    CurrentFolder, DefaultFolder, Destination, DestinationFile, PreviousFile, SourceFile,
};
use super::io::{
    Entry, LOCK_FILE, Tree, create_target, failure_io, folder, hash_file, inside, label,
    lock_source, remove_destination_file, remove_previous_file, resolve_path, same_path, target,
    tree,
};

pub(super) fn copy(
    current: &CurrentFolder,
    default: &DefaultFolder,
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
    let folder_name = label(target.path());
    let exists = match fs::symlink_metadata(current.path()) {
        Ok(meta) if meta.file_type().is_symlink() => {
            return Err(ModelsFolderError::new(
                ModelsFolderFailure::Symlink,
                format!("{} is a symbolic link", current.path().display()),
            ));
        }
        Ok(meta) if meta.is_dir() => true,
        Ok(_) => {
            return Err(folder(
                current.path(),
                "the models folder is not a directory",
            ));
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => false,
        Err(err) => return Err(failure_io(current.path(), &err)),
    };
    if !exists {
        validate(current, default, chosen, forbidden, free_space, 0, None)?;
        if cancel.is_cancelled() {
            return Ok(ModelsFolderCopy::Cancelled);
        }
        create_target(&target)?;
        return Ok(ModelsFolderCopy::Moved {
            folder: folder_name,
            copied: false,
        });
    }
    let _lock = lock_source(current.path())?;
    leftovers::remove(current.path());
    let source = tree(current.path())?
        .ok_or_else(|| folder(current.path(), "the models folder went away"))?;
    let link = keeps_links(current, default, forbidden, chosen, &source);
    validate(
        current,
        default,
        chosen,
        forbidden,
        free_space,
        source.missing_from(&target, link),
        Some(&source),
    )?;
    if cancel.is_cancelled() {
        return Ok(ModelsFolderCopy::Cancelled);
    }
    let kept = target.path().ancestors().find(|folder| folder.is_dir());
    create_target(&target)?;
    // Only now that the destination is checked.
    leftovers::remove(target.path());
    let mut placed = Vec::new();
    // Cancelled after the last file: nothing is moved either.
    let whole = copy_entries(
        current,
        &target,
        &source,
        link,
        &mut placed,
        progress,
        cancel,
    )
    .map(|whole| whole && !cancel.is_cancelled());
    if !matches!(whole, Ok(true)) {
        undo(&target, kept, &source, &placed);
    }
    Ok(if whole? {
        ModelsFolderCopy::Moved {
            folder: folder_name,
            copied: true,
        }
    } else {
        ModelsFolderCopy::Cancelled
    })
}

/// Takes back a copy cancelled or failed: the files it `placed`, then the
/// folders it leaves empty, up to `kept`, which was there before. A file the
/// destination already held stays.
fn undo(target: &Destination, kept: Option<&Path>, source: &Tree, placed: &[DestinationFile]) {
    for file in placed {
        if let Err(error) = remove_destination_file(file) {
            tracing::warn!(reason = %error.reason, "a copied file was left in place");
        }
    }
    let paths: Vec<_> = source
        .entries
        .iter()
        .map(|entry| target.file(&entry.relative))
        .collect();
    let folders: BTreeSet<_> = paths
        .iter()
        .flat_map(|file| file.path().ancestors().skip(1))
        .chain(target.path().ancestors())
        .filter(|folder| kept.is_some_and(|kept| *folder != kept && folder.starts_with(kept)))
        .collect();
    // A folder sorts before those it holds: the deepest go first.
    for folder in folders.into_iter().rev() {
        // Refused by the system when it is not empty: it stays then.
        if let Err(error) = fs::remove_dir(folder) {
            tracing::debug!(%error, folder = %folder.display(), "a folder of the copy stays");
        }
    }
}

/// Whether `previous`, not found, was deleted: the folder the user had chosen
/// (`<chosen>/Jarvis/models`) is still there. When it is gone too, its disk
/// may only be unplugged.
fn was_deleted(previous: &PreviousModelsFolder) -> bool {
    previous.path().ancestors().nth(2).is_some_and(Path::is_dir)
}

fn copy_entries(
    current: &CurrentFolder,
    target: &Destination,
    source: &Tree,
    link: bool,
    placed: &mut Vec<DestinationFile>,
    progress: &(dyn Fn(ModelsFolderProgress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<bool, ModelsFolderError> {
    let mut done = 0_u64;
    let mut buffer = vec![0_u8; BLOCK_BYTES];
    // Without links, the other names of a file are copied too.
    let mut total = if link {
        source.total
    } else {
        source.total.saturating_add(source.linked)
    };
    for entry in &source.entries {
        if cancel.is_cancelled() {
            return Ok(false);
        }
        let from = current.file(&entry.relative);
        let to = target.file(&entry.relative);
        match existing_identical(&from, &to, entry.size, cancel)? {
            Existing::Same => {
                if !(link && entry.link_of.is_some()) {
                    done = done.saturating_add(entry.size);
                }
                progress(ModelsFolderProgress {
                    done_bytes: Bytes::new(done),
                    total_bytes: Bytes::new(total),
                });
                continue;
            }
            Existing::Cancelled => return Ok(false),
            Existing::Missing => {}
        }
        if cancel.is_cancelled() {
            return Ok(false);
        }
        if link && let Some(first) = &entry.link_of {
            // The first name sorts earlier: it is there, verified.
            match link_file(&from, &target.file(first), &to, cancel)? {
                Linked::Done => {
                    placed.push(to);
                    continue;
                }
                Linked::Refused => total = total.saturating_add(entry.size),
                Linked::Cancelled => return Ok(false),
            }
        }
        let Some(next) = copy_one(
            entry,
            &from,
            &to,
            done,
            total,
            &mut buffer,
            progress,
            cancel,
        )?
        else {
            return Ok(false);
        };
        placed.push(to);
        done = next;
    }
    Ok(true)
}

fn create_parent(to: &DestinationFile) -> Result<(), ModelsFolderError> {
    match to.path().parent() {
        Some(parent) => fs::create_dir_all(parent).map_err(|err| failure_io(parent, &err)),
        None => Ok(()),
    }
}

/// What became of another name of a file.
#[derive(Debug, PartialEq, Eq)]
enum Linked {
    Done,
    /// The file is copied instead.
    Refused,
    Cancelled,
}

/// Gives `to` as another name of the copy at `first`, once `from` holds the
/// same bytes: some file systems (`ReFS`) may give two files one identity
/// (`same-file`, `src/win.rs`). Refused when the bytes differ or the disk
/// takes no link.
fn link_file(
    from: &SourceFile,
    first: &DestinationFile,
    to: &DestinationFile,
    cancel: &CancellationToken,
) -> Result<Linked, ModelsFolderError> {
    let (Some(expected), Some(found)) = (
        hash_file(from.path(), cancel)?,
        hash_file(first.path(), cancel)?,
    ) else {
        return Ok(Linked::Cancelled);
    };
    if expected != found {
        return Ok(Linked::Refused);
    }
    create_parent(to)?;
    match fs::hard_link(first.path(), to.path()) {
        Ok(()) => Ok(Linked::Done),
        Err(error) => {
            tracing::debug!(%error, file = %to.path().display(), "copied, the link was refused");
            Ok(Linked::Refused)
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "the copy step carries the progress and cancellation for one file"
)]
fn copy_one(
    entry: &Entry,
    from: &SourceFile,
    to: &DestinationFile,
    done: u64,
    total: u64,
    buffer: &mut [u8],
    progress: &(dyn Fn(ModelsFolderProgress) + Send + Sync),
    cancel: &CancellationToken,
) -> Result<Option<u64>, ModelsFolderError> {
    create_parent(to)?;
    let mut input = File::open(from.path()).map_err(|err| failure_io(from.path(), &err))?;
    let mut part = tempfile::Builder::new()
        .prefix(PART_PREFIX)
        .suffix(PART_SUFFIX)
        .tempfile_in(to.path().parent().unwrap_or_else(|| Path::new(".")))
        .map_err(|err| failure_io(to.path(), &err))?;
    let mut hasher = Sha256::new();
    let mut written = 0_u64;
    loop {
        if cancel.is_cancelled() {
            return Ok(None);
        }
        let read = input
            .read(buffer)
            .map_err(|err| failure_io(from.path(), &err))?;
        if read == 0 {
            break;
        }
        let chunk = &buffer[..read];
        part.write_all(chunk)
            .map_err(|err| failure_io(to.path(), &err))?;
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
            format!("{} changed while it was copied", from.path().display()),
        ));
    }
    if cancel.is_cancelled() {
        return Ok(None);
    }
    part.as_file()
        .sync_all()
        .map_err(|err| failure_io(to.path(), &err))?;
    let Some(copied) = hash_file(part.path(), cancel)? else {
        return Ok(None);
    };
    if copied != Sha256Digest::of(hasher) {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Verify,
            format!("{} did not copy identically", from.path().display()),
        ));
    }
    if cancel.is_cancelled() {
        return Ok(None);
    }
    part.persist_noclobber(to.path()).map_err(|err| {
        if err.error.kind() == io::ErrorKind::AlreadyExists {
            ModelsFolderError::new(
                ModelsFolderFailure::Conflict,
                format!("{} appeared meanwhile", to.path().display()),
            )
        } else {
            failure_io(to.path(), &err.error)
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
    from: &SourceFile,
    to: &DestinationFile,
    size: u64,
    cancel: &CancellationToken,
) -> Result<Existing, ModelsFolderError> {
    let meta = match fs::symlink_metadata(to.path()) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Existing::Missing),
        Err(err) => return Err(failure_io(to.path(), &err)),
    };
    if meta.file_type().is_symlink() {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Symlink,
            format!("{} is a symbolic link", to.path().display()),
        ));
    }
    if !meta.is_file() {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Conflict,
            format!("{} is not a file", to.path().display()),
        ));
    }
    if cancel.is_cancelled() {
        return Ok(Existing::Cancelled);
    }
    if meta.len() != size {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Conflict,
            format!("{} differs in size", to.path().display()),
        ));
    }
    // Two stopped hashes are both `None`, never « identical ».
    let (Some(source), Some(found)) = (
        hash_file(from.path(), cancel)?,
        hash_file(to.path(), cancel)?,
    ) else {
        return Ok(Existing::Cancelled);
    };
    if source == found {
        Ok(Existing::Same)
    } else {
        Err(ModelsFolderError::new(
            ModelsFolderFailure::Conflict,
            format!("{} differs", to.path().display()),
        ))
    }
}

pub(super) fn cleanup(
    current: &CurrentFolder,
    default: &DefaultFolder,
    previous: &PreviousModelsFolder,
) -> Result<(), ModelsFolderError> {
    let canonical_current = resolve_path(current.path());
    let canonical_previous = resolve_path(previous.path());
    if same_path(&canonical_current, &canonical_previous) {
        return Ok(());
    }
    if inside(&canonical_previous, &canonical_current)
        || inside(&canonical_current, &canonical_previous)
    {
        return Err(folder(
            previous.path(),
            "the previous models folder overlaps the current one",
        ));
    }
    let meta = match fs::symlink_metadata(previous.path()) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound && was_deleted(previous) => {
            return Ok(());
        }
        Err(err) => return Err(failure_io(previous.path(), &err)),
    };
    if meta.file_type().is_symlink() {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Symlink,
            format!("{} is a symbolic link", previous.path().display()),
        ));
    }
    if !meta.is_dir() {
        return Err(folder(
            previous.path(),
            "the previous models folder is not a directory",
        ));
    }
    let lock = lock_source(previous.path())?;
    leftovers::remove(previous.path());
    let mut directories = delete_copied(current, previous)?;
    drop(lock);
    remove_previous_file(&PreviousFile::in_folder(previous, Path::new(LOCK_FILE)))?;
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
    if !same_path(&canonical_previous, &resolve_path(default.path())) {
        remove_empty_parent(previous);
    }
    Ok(())
}

/// Deletes from `previous` the files identical in `current`, and returns its
/// folders.
fn delete_copied(
    current: &CurrentFolder,
    previous: &PreviousModelsFolder,
) -> Result<Vec<PathBuf>, ModelsFolderError> {
    // A start has no « Annuler »: this token never fires.
    let never = CancellationToken::new();
    let mut directories = vec![previous.path().to_path_buf()];
    let mut stack = vec![previous.path().to_path_buf()];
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
            let Ok(relative) = path.strip_prefix(previous.path()) else {
                continue;
            };
            if relative == Path::new(LOCK_FILE) {
                continue;
            }
            let previous_file = PreviousFile::in_folder(previous, relative);
            let current_file = current.file(relative);
            let Ok(current_meta) = fs::symlink_metadata(current_file.path()) else {
                continue;
            };
            if !current_meta.is_file() || current_meta.len() != meta.len() {
                continue;
            }
            // The model in use by another path: deleting it would lose it.
            if same_file::is_same_file(previous_file.path(), current_file.path())
                .map_err(|err| failure_io(previous_file.path(), &err))?
            {
                continue;
            }
            if let (Some(old), Some(new)) = (
                hash_file(previous_file.path(), &never)?,
                hash_file(current_file.path(), &never)?,
            ) && old == new
            {
                remove_previous_file(&previous_file)?;
            }
        }
    }
    Ok(directories)
}

/// Removes the `Jarvis` folder a move made above `previous`, once `previous`
/// is gone and nothing else is in it. The uninstaller does the same.
fn remove_empty_parent(previous: &PreviousModelsFolder) {
    let jarvis = previous.path().parent().filter(|parent| {
        parent
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("Jarvis"))
    });
    // A link is not a folder a move made: removing it would unlink what the
    // user set up. The system refuses a folder that is not empty: it stays.
    if let Some(jarvis) = jarvis
        && fs::symlink_metadata(jarvis).is_ok_and(|meta| meta.is_dir())
        && let Err(error) = fs::remove_dir(jarvis)
    {
        tracing::debug!(%error, folder = %jarvis.display(), "the folder above the old models stays");
    }
}

#[cfg(test)]
mod tests {
    use super::{CancellationToken, CurrentFolder, Destination, Linked, Path, fs, link_file};

    #[test]
    fn a_name_whose_bytes_differ_is_not_linked_to_the_first_copy() {
        let temp = tempfile::tempdir().unwrap();
        let current = CurrentFolder::new(temp.path().join("from"));
        let target = Destination::new(temp.path().join("to"));
        fs::create_dir_all(current.path()).unwrap();
        fs::create_dir_all(target.path()).unwrap();
        fs::write(current.path().join("b"), b"other").unwrap();
        fs::write(target.path().join("a"), b"first").unwrap();
        let (a, b) = (Path::new("a"), Path::new("b"));

        let linked = link_file(
            &current.file(b),
            &target.file(a),
            &target.file(b),
            &CancellationToken::new(),
        )
        .unwrap();

        assert_eq!(linked, Linked::Refused);
        assert!(!target.path().join("b").exists());
    }
}
