//! Disk helpers of `ModelsRelocation`: folder trees, hashing, path
//! comparison and the destination's lock and folders.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io;
use std::path::{Component, Path, PathBuf};

use jarvis_protocol::{ModelsFolder, ModelsFolderError, ModelsFolderFailure};
use tokio_util::sync::CancellationToken;

use crate::digest::{Sha256Digest, hash_prefix};
use crate::leftovers;

use super::folders::{DefaultFolder, Destination, DestinationFile, PreviousFile};

/// The lock file an `Installer` or a move holds, never copied.
pub(super) const LOCK_FILE: &str = ".lock";

/// A file of a folder tree to copy: its path relative to the models folder,
/// its size and, when it is a hard link of an earlier entry, that entry's
/// path.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub(super) relative: PathBuf,
    pub(super) size: u64,
    pub(super) link_of: Option<PathBuf>,
}

/// The files of a folder tree, its lock file, the temporary files of a move
/// and symbolic links left out (a symbolic link is refused before this is
/// built).
pub(super) struct Tree {
    pub(super) entries: Vec<Entry>,
    /// The bytes of the files, each counted once however many names it has.
    pub(super) total: u64,
    /// The bytes of the other names: what a disk without hard links takes
    /// beyond `total`.
    pub(super) linked: u64,
}

impl Tree {
    /// The bytes still to copy into `target`: the files it holds with the
    /// same size are compared there, and take no more room, nor does another
    /// name of a file when `target` can `link` it.
    pub(super) fn missing_from(&self, target: &Destination, link: bool) -> u64 {
        self.entries
            .iter()
            .filter(|entry| !(link && entry.link_of.is_some()))
            .filter(|entry| {
                !fs::symlink_metadata(target.file(&entry.relative).path())
                    .is_ok_and(|meta| meta.is_file() && meta.len() == entry.size)
            })
            .map(|entry| entry.size)
            .fold(0, u64::saturating_add)
    }
}

pub(super) fn failure_io(path: &Path, source: &io::Error) -> ModelsFolderError {
    let failure = match source.kind() {
        io::ErrorKind::PermissionDenied => ModelsFolderFailure::ReadOnly,
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => ModelsFolderFailure::DiskFull,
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
                if relative == Path::new(LOCK_FILE)
                    || leftovers::is_part(entry.file_name().as_os_str())
                {
                    continue;
                }
                entries.push(Entry {
                    relative,
                    size: meta.len(),
                    link_of: None,
                });
            }
        }
    }
    entries.sort_by(|a, b| a.relative.cmp(&b.relative));
    find_links(root, &mut entries);
    let (mut total, mut linked) = (0_u64, 0_u64);
    for entry in &entries {
        let sum = if entry.link_of.is_some() {
            &mut linked
        } else {
            &mut total
        };
        *sum = sum
            .checked_add(entry.size)
            .ok_or_else(|| folder(root, "the folder is too large to measure"))?;
    }
    Ok(Some(Tree {
        entries,
        total,
        linked,
    }))
}

/// Notes on each entry the first one that is the same file by the system's
/// identity. Only files of one size are compared, two open at a time: an
/// archive holds hundreds of files. A file whose identity cannot be read (gone
/// meanwhile, or not openable) is taken as its own: it is counted and copied
/// apart, and the copy says when it cannot be read.
fn find_links(root: &Path, entries: &mut [Entry]) {
    let mut firsts: BTreeMap<u64, Vec<PathBuf>> = BTreeMap::new();
    for entry in entries {
        let path = root.join(&entry.relative);
        let same_size = firsts.entry(entry.size).or_default();
        for first in same_size.iter() {
            match same_file::is_same_file(root.join(first), &path) {
                Ok(true) => {
                    // A copy: the first name stays in the list for the next ones.
                    entry.link_of = Some(first.clone());
                    break;
                }
                Ok(false) => {}
                Err(error) => {
                    tracing::debug!(%error, file = %path.display(), "the file's identity is unread");
                }
            }
        }
        if entry.link_of.is_none() {
            // A copy: the entry keeps its path.
            same_size.push(entry.relative.clone());
        }
    }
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

/// The SHA-256 of the file at `path`, or `None` once `cancel` fires.
pub(super) fn hash_file(
    path: &Path,
    cancel: &CancellationToken,
) -> Result<Option<Sha256Digest>, ModelsFolderError> {
    hash_prefix(path, u64::MAX, cancel)
        .map(|hashed| hashed.map(Sha256Digest::of))
        .map_err(|err| failure_io(path, &err))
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
    use super::{
        Entry, ModelsFolderFailure, Path, failure_io, find_links, fs, inside, io, same_path,
    };

    #[test]
    fn a_file_gone_before_its_identity_is_read_is_its_own() {
        let temp = tempfile::tempdir().unwrap();
        fs::write(temp.path().join("a"), b"abc").unwrap();
        let mut entries = ["a", "gone"].map(|name| Entry {
            relative: name.into(),
            size: 3,
            link_of: None,
        });

        find_links(temp.path(), &mut entries);

        assert!(entries.iter().all(|entry| entry.link_of.is_none()));
    }

    #[test]
    fn a_full_disk_or_quota_is_said_as_such() {
        for kind in [io::ErrorKind::StorageFull, io::ErrorKind::QuotaExceeded] {
            let error = failure_io(Path::new("m"), &io::Error::from(kind));
            assert_eq!(error.failure, ModelsFolderFailure::DiskFull, "{kind}");
        }
    }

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
