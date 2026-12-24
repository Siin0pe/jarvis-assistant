//! Checking a move's destination: path rules, protected folders,
//! writability, free space and what a destination already holds.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jarvis_protocol::{
    Bytes, ModelsFolderDestination, ModelsFolderError, ModelsFolderFailure, ModelsFolderInfo,
};

use crate::space::{FreeSpace, RESERVE};

use super::io::{Tree, failure_io, folder, inside, label, resolve_path, same_path, target, tree};

pub(super) fn info(
    current: &Path,
    default: &Path,
    free_space: &FreeSpace,
) -> Result<ModelsFolderInfo, ModelsFolderError> {
    let folder = label(current);
    let is_default = same_path(&resolve_path(current), &resolve_path(default));
    match tree(current)? {
        None => Ok(ModelsFolderInfo {
            folder,
            size_bytes: Bytes::new(0),
            free_bytes: None,
            present: false,
            is_default,
        }),
        Some(tree) => Ok(ModelsFolderInfo {
            folder,
            size_bytes: Bytes::new(tree.total),
            free_bytes: free_space(current).map(Bytes::new),
            present: true,
            is_default,
        }),
    }
}

pub(super) fn check(
    current: &Path,
    default: &Path,
    forbidden: &[PathBuf],
    free_space: &FreeSpace,
    chosen: Option<&str>,
) -> ModelsFolderDestination {
    let source = match tree(current) {
        Ok(source) => source,
        Err(error) => {
            return refused(chosen, default, Bytes::new(0), None, error.failure);
        }
    };
    let needed = Bytes::new(source.as_ref().map_or(0, |tree| tree.total));
    let Ok(target) = target(default, chosen) else {
        return ModelsFolderDestination {
            folder: chosen.unwrap_or_default().to_owned(),
            needed_bytes: needed,
            free_bytes: None,
            failure: Some(ModelsFolderFailure::Invalid),
        };
    };
    let folder = label(&target);
    let missing = source.as_ref().map_or(0, |tree| tree.missing_from(&target));
    let needed = Bytes::new(missing);
    match validate(
        current,
        &target,
        chosen.is_some(),
        forbidden,
        free_space,
        missing,
        source.as_ref(),
    ) {
        Ok(free) => ModelsFolderDestination {
            folder,
            needed_bytes: needed,
            free_bytes: free.map(Bytes::new),
            failure: None,
        },
        Err(error) => ModelsFolderDestination {
            folder,
            needed_bytes: needed,
            free_bytes: None,
            failure: Some(error.failure),
        },
    }
}

fn refused(
    chosen: Option<&str>,
    default: &Path,
    needed: Bytes,
    free: Option<Bytes>,
    failure: ModelsFolderFailure,
) -> ModelsFolderDestination {
    ModelsFolderDestination {
        folder: match chosen {
            Some(chosen) => chosen.to_owned(),
            None => label(default),
        },
        needed_bytes: needed,
        free_bytes: free,
        failure: Some(failure),
    }
}

/// Checks the destination, with room for the `missing` bytes to copy, and
/// returns its free space when known.
pub(super) fn validate(
    current: &Path,
    target: &Path,
    chosen: bool,
    forbidden: &[PathBuf],
    free_space: &FreeSpace,
    missing: u64,
    source: Option<&Tree>,
) -> Result<Option<u64>, ModelsFolderError> {
    let canonical_target = resolve_path(target);
    let canonical_current = resolve_path(current);
    if same_path(&canonical_target, &canonical_current) {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Current,
            format!("{} is the models folder in use", target.display()),
        ));
    }
    if inside(&canonical_target, &canonical_current)
        || inside(&canonical_current, &canonical_target)
    {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Protected,
            format!("{} overlaps the models folder in use", target.display()),
        ));
    }
    if chosen
        && forbidden.iter().any(|folder| {
            let canonical = resolve_path(folder);
            same_path(&canonical_target, &canonical) || inside(&canonical_target, &canonical)
        })
    {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Protected,
            format!("{} is inside a folder Jarvis guards", target.display()),
        ));
    }
    let (existing, probe) = existing_ancestor(target)?;
    check_components(&existing, target)?;
    let meta = fs::metadata(&probe).map_err(|err| failure_io(&probe, &err))?;
    if !meta.is_dir() {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Conflict,
            format!("{} is not a folder", probe.display()),
        ));
    }
    // Written to, not read from its attributes: Windows marks « Documents »
    // or the desktop read-only while anyone can write in them.
    let probe_file = tempfile::Builder::new()
        .prefix(".jarvis-move-check-")
        .tempfile_in(&probe)
        .map_err(|err| failure_io(&probe, &err))?;
    drop(probe_file);
    let free = free_space(&probe);
    if let Some(free) = free
        && free < missing.saturating_add(RESERVE)
    {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::DiskFull,
            format!(
                "{} has {free} bytes free, {} needed with the reserve",
                probe.display(),
                missing.saturating_add(RESERVE)
            ),
        ));
    }
    if let Some(source) = source
        && fs::symlink_metadata(target).is_ok()
    {
        check_existing(target, source)?;
    }
    Ok(free)
}

fn check_existing(target: &Path, source: &Tree) -> Result<(), ModelsFolderError> {
    let destination = tree(target)?.ok_or_else(|| folder(target, "the destination went away"))?;
    for entry in &source.entries {
        let path = target.join(&entry.relative);
        if let Ok(meta) = fs::symlink_metadata(&path) {
            if meta.file_type().is_symlink() {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Symlink,
                    format!("{} is a symbolic link", path.display()),
                ));
            }
            if !meta.is_file() {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Conflict,
                    format!("{} is not a file", path.display()),
                ));
            }
        }
        if let Some(found) = destination
            .entries
            .iter()
            .find(|known| known.relative == entry.relative)
            && found.size != entry.size
        {
            return Err(ModelsFolderError::new(
                ModelsFolderFailure::Conflict,
                format!("{} differs in size", path.display()),
            ));
        }
        for parent in entry.relative.ancestors().skip(1) {
            if parent.as_os_str().is_empty() {
                continue;
            }
            let path = target.join(parent);
            if let Ok(meta) = fs::symlink_metadata(&path)
                && (!meta.is_dir() || meta.file_type().is_symlink())
            {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Conflict,
                    format!("{} is in the way", path.display()),
                ));
            }
        }
    }
    Ok(())
}

fn existing_ancestor(target: &Path) -> Result<(PathBuf, PathBuf), ModelsFolderError> {
    for ancestor in target.ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(meta) if meta.is_dir() => {
                return Ok((ancestor.to_path_buf(), ancestor.to_path_buf()));
            }
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Symlink,
                    format!("{} is a symbolic link", ancestor.display()),
                ));
            }
            Ok(_) => {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Conflict,
                    format!("{} is not a folder", ancestor.display()),
                ));
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(failure_io(ancestor, &err)),
        }
    }
    Err(folder(target, "no existing folder above the destination"))
}

fn check_components(existing: &Path, target: &Path) -> Result<(), ModelsFolderError> {
    let mut path = existing.to_path_buf();
    let Ok(relative) = target.strip_prefix(existing) else {
        return Ok(());
    };
    for part in relative.components() {
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Symlink,
                    format!("{} is a symbolic link", path.display()),
                ));
            }
            Ok(meta) if !meta.is_dir() => {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Conflict,
                    format!("{} is not a folder", path.display()),
                ));
            }
            Ok(_) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => break,
            Err(err) => return Err(failure_io(&path, &err)),
        }
    }
    Ok(())
}
