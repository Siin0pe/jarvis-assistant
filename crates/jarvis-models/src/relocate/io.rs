//! Disk helpers of `ModelsRelocation`: folder trees, hashing, path
//! comparison and the destination's lock and folders.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read as _};
use std::path::{Component, Path, PathBuf};

use jarvis_protocol::{ModelsFolder, ModelsFolderError, ModelsFolderFailure};
use sha2::{Digest as _, Sha256};

use super::folders::{DefaultFolder, Destination, DestinationFile, PreviousFile};

/// The block read and written at a time, as the download's disk side uses
/// (1 MiB).
pub(super) const CHUNK_BYTES: usize = 1024 * 1024;

/// The lock file an `Installer` or a move holds, never copied.
pub(super) const LOCK_FILE: &str = ".lock";

/// A file of a folder tree to copy: its path relative to the models folder
/// and its size.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub(super) relative: PathBuf,
    pub(super) size: u64,
}

/// The files of a folder tree, its lock file and symbolic links left out
/// (a symbolic link is refused before this is built).
pub(super) struct Tree {
    pub(super) entries: Vec<Entry>,
    pub(super) total: u64,
}

impl Tree {
    /// The bytes still to copy into `target`: the files it holds with the
    /// same size are compared there, and take no more room.
    pub(super) fn missing_from(&self, target: &Destination) -> u64 {
        self.entries
            .iter()
            .filter(|entry| {
                !fs::symlink_metadata(target.file(&entry.relative).path())
                    .is_ok_and(|meta| meta.is_file() && meta.len() == entry.size)
            })
            .map(|entry| entry.size)
            .sum()
    }
}

pub(super) fn failure_io(path: &Path, source: &io::Error) -> ModelsFolderError {
    let failure = match source.kind() {
        io::ErrorKind::PermissionDenied => ModelsFolderFailure::ReadOnly,
        _ => ModelsFolderFailure::Folder,
    };
    ModelsFolderError::new(failure, format!("{}: {source}", path.display()))
}

pub(super) fn folder(path: &Path, reason: impl std::fmt::Display) -> ModelsFolderError {
    ModelsFolderError::new(
        ModelsFolderFailure::Folder,
        format!("{}: {reason}", path.display()),
    )
}

pub(super) fn remove_destination_file(file: &DestinationFile) -> Result<(), ModelsFolderError> {
    remove_if_present(file.path())
}

pub(super) fn remove_previous_file(file: &PreviousFile) -> Result<(), ModelsFolderError> {
    remove_if_present(file.path())
}

fn remove_if_present(path: &Path) -> Result<(), ModelsFolderError> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(failure_io(path, &err)),
    }
}

pub(super) fn tree(root: &Path) -> Result<Option<Tree>, ModelsFolderError> {
    let meta = match fs::symlink_metadata(root) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(failure_io(root, &err)),
    };
    if meta.file_type().is_symlink() {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Symlink,
            format!("{} is a symbolic link", root.display()),
        ));
    }
    if !meta.is_dir() {
        return Err(folder(root, "not a directory"));
    }
    let mut entries = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    let mut total = 0_u64;
    while let Some(dir) = stack.pop() {
        let listing = fs::read_dir(&dir).map_err(|err| failure_io(&dir, &err))?;
        for entry in listing {
            let entry = entry.map_err(|err| failure_io(&dir, &err))?;
            let path = entry.path();
            let meta = fs::symlink_metadata(&path).map_err(|err| failure_io(&path, &err))?;
            if meta.file_type().is_symlink() {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Symlink,
                    format!("{} is a symbolic link", path.display()),
                ));
            }
            let relative = path
                .strip_prefix(root)
                .map_err(|err| folder(&path, err))?
                .to_path_buf();
            if meta.is_dir() {
                stack.push(path);
            } else if meta.is_file() {
                if relative == Path::new(LOCK_FILE) {
                    continue;
                }
                total = total
                    .checked_add(meta.len())
                    .ok_or_else(|| folder(&path, "the folder is too large to measure"))?;
                entries.push(Entry {
                    relative,
                    size: meta.len(),
                });
            }
        }
    }
    entries.sort_by(|a, b| a.relative.cmp(&b.relative));
    Ok(Some(Tree { entries, total }))
}

pub(super) fn lock_source(current: &Path) -> Result<File, ModelsFolderError> {
    let path = current.join(LOCK_FILE);
    if let Ok(meta) = fs::symlink_metadata(&path) {
        if meta.file_type().is_symlink() {
            return Err(ModelsFolderError::new(
                ModelsFolderFailure::Symlink,
                format!("{} is a symbolic link", path.display()),
            ));
        }
        if !meta.is_file() {
            return Err(folder(&path, "the lock is not a file"));
        }
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|err| failure_io(&path, &err))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(ModelsFolderError::new(
            ModelsFolderFailure::Busy,
            format!("{} is held by another process", path.display()),
        )),
        Err(TryLockError::Error(err)) => Err(failure_io(&path, &err)),
    }
}

pub(super) fn create_target(target: &Destination) -> Result<(), ModelsFolderError> {
    fs::create_dir_all(target.path()).map_err(|err| failure_io(target.path(), &err))
}

pub(super) fn hash_file(path: &Path) -> Result<[u8; 32], ModelsFolderError> {
    let mut file = File::open(path).map_err(|err| failure_io(path, &err))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0_u8; CHUNK_BYTES];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|err| failure_io(path, &err))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().into())
}

pub(super) fn target(
    default: &DefaultFolder,
    chosen: Option<&str>,
) -> Result<Destination, &'static str> {
    match chosen {
        None => Ok(default.as_destination()),
        Some(chosen) => {
            ModelsFolder::for_chosen(chosen).map(|folder| Destination::new(folder.path()))
        }
    }
}

pub(super) fn label(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub(super) fn resolve_path(path: &Path) -> PathBuf {
    soft_canonicalize::soft_canonicalize(path).unwrap_or_else(|err| {
        tracing::debug!(path = %path.display(), %err, "the path cannot be resolved");
        path.to_path_buf()
    })
}

fn same_component(a: Component<'_>, b: Component<'_>) -> bool {
    std::mem::discriminant(&a) == std::mem::discriminant(&b)
        && caseless::canonical_caseless_match_str(
            &a.as_os_str().to_string_lossy(),
            &b.as_os_str().to_string_lossy(),
        )
}

fn same_names(a: &Path, b: &Path) -> bool {
    let mut left = a.components();
    let mut right = b.components();
    loop {
        match (left.next(), right.next()) {
            (Some(a), Some(b)) => {
                if !same_component(a, b) {
                    return false;
                }
            }
            (None, None) => return true,
            _ => return false,
        }
    }
}

fn inside_names(child: &Path, parent: &Path) -> bool {
    let mut child_parts = child.components();
    for parent_part in parent.components() {
        let Some(child_part) = child_parts.next() else {
            return false;
        };
        if !same_component(child_part, parent_part) {
            return false;
        }
    }
    child_parts.next().is_some()
}

/// Whether both paths, resolved, lead to the same folder: by their names
/// (Unicode canonical caseless match, ADR-0028), or by what the system
/// says they are, since a network share or a bind mount gives a folder a
/// second path.
pub(super) fn same_path(a: &Path, b: &Path) -> bool {
    same_names(a, b) || is_same(a, b)
}

/// Whether `child`, resolved, is below `parent`: by their names (Unicode
/// canonical caseless match, ADR-0028), or because one of the folders
/// above it is `parent` by another path.
pub(super) fn inside(child: &Path, parent: &Path) -> bool {
    inside_names(child, parent)
        || child
            .ancestors()
            .skip(1)
            .any(|above| is_same(above, parent))
}

/// A folder that is absent, or that Jarvis cannot open, is not the other
/// one: Jarvis opens the models folder. A deletion does not rely on this,
/// but on [`same_file::is_same_file`] and its error.
fn is_same(a: &Path, b: &Path) -> bool {
    same_file::is_same_file(a, b).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::{Path, fs, inside, same_path};

    #[test]
    fn a_sibling_with_a_common_prefix_is_not_inside_it() {
        assert!(inside(
            Path::new("/models/Jarvis/models/a"),
            Path::new("/models/Jarvis/models")
        ));
        assert!(!inside(
            Path::new("/models/Jarvis/models-two"),
            Path::new("/models/Jarvis/models")
        ));
        assert!(same_path(
            Path::new("/Models/Jarvis/models"),
            Path::new("/models/jarvis/MODELS")
        ));
        assert!(inside(
            Path::new("/Caf\u{e9}/Jarvis/models/x"),
            Path::new("/CAFE\u{301}/Jarvis/models")
        ));
        assert!(same_path(
            Path::new("/Stra\u{df}e/Jarvis/models"),
            Path::new("/STRASSE/jarvis/MODELS")
        ));
    }

    #[test]
    fn two_paths_of_one_item_are_the_same_whatever_their_names() {
        let temp = tempfile::tempdir().expect("a folder");
        let (one, two) = (temp.path().join("one"), temp.path().join("two"));
        fs::write(&one, b"weights").expect("written");
        fs::hard_link(&one, &two).expect("linked");
        assert!(same_path(&one, &two));
        fs::write(temp.path().join("copy"), b"weights").expect("written");
        assert!(!same_path(&one, &temp.path().join("copy")));
        assert!(!same_path(&one, &temp.path().join("absent")));
    }
}
