//! Checking a move's destination: path rules, protected folders,
//! writability, free space and what a destination already holds.

use std::fs;
use std::path::PathBuf;

use jarvis_protocol::{
    Bytes, ModelsFolderDestination, ModelsFolderError, ModelsFolderFailure, ModelsFolderInfo,
};

use crate::leftovers;
use crate::space::{FreeSpace, RESERVE, can_hard_link};

use super::destination::{CheckedDestination, check_with_probe};
use super::folders::{CurrentFolder, DefaultFolder, Destination};
use super::io::{Tree, failure_io, folder, label, resolve_path, same_path, target, tree};

pub(super) fn info(
    current: &CurrentFolder,
    default: &DefaultFolder,
    free_space: &FreeSpace,
) -> Result<ModelsFolderInfo, ModelsFolderError> {
    let folder = label(current.path());
    let is_default = same_path(&resolve_path(current.path()), &resolve_path(default.path()));
    match tree(current.path())? {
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
            free_bytes: free_space(current.path()).map(Bytes::new),
            present: true,
            is_default,
        }),
    }
}

pub(super) fn check(
    current: &CurrentFolder,
    default: &DefaultFolder,
    forbidden: &[PathBuf],
    free_space: &FreeSpace,
    chosen: Option<&str>,
) -> ModelsFolderDestination {
    let source = match tree(current.path()) {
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
    let folder = label(target.path());
    let missing = source.as_ref().map_or(0, |tree| {
        let link = keeps_links(current, default, forbidden, chosen, tree);
        tree.missing_from(&target, link)
    });
    let needed = Bytes::new(missing);
    match validate(
        current,
        default,
        chosen,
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

/// Whether the files of `source` with several names stay linked at the
/// destination. Tried only once its path rules pass, so nothing is written
/// in a guarded folder.
pub(super) fn keeps_links(
    current: &CurrentFolder,
    default: &DefaultFolder,
    forbidden: &[PathBuf],
    chosen: Option<&str>,
    source: &Tree,
) -> bool {
    if !source.entries.iter().any(|entry| entry.link_of.is_some()) {
        return false;
    }
    match check_with_probe(current, default, forbidden, chosen) {
        Ok((CheckedDestination::Chosen(_), probe)) => can_hard_link(&probe),
        // Chosen as a folder, the default one is refused: it is guarded.
        Ok((CheckedDestination::Default(_), probe)) => chosen.is_none() && can_hard_link(&probe),
        Ok((CheckedDestination::Current { .. }, _)) | Err(_) => false,
    }
}

fn refused(
    chosen: Option<&str>,
    default: &DefaultFolder,
    needed: Bytes,
    free: Option<Bytes>,
    failure: ModelsFolderFailure,
) -> ModelsFolderDestination {
    ModelsFolderDestination {
        folder: match chosen {
            Some(chosen) => chosen.to_owned(),
            None => label(default.path()),
        },
        needed_bytes: needed,
        free_bytes: free,
        failure: Some(failure),
    }
}

/// Checks the destination, with room for the `missing` bytes to copy, and
/// returns its free space when known.
pub(super) fn validate(
    current: &CurrentFolder,
    default: &DefaultFolder,
    chosen: Option<&str>,
    forbidden: &[PathBuf],
    free_space: &FreeSpace,
    missing: u64,
    source: Option<&Tree>,
) -> Result<Option<u64>, ModelsFolderError> {
    let (checked, probe) = check_with_probe(current, default, forbidden, chosen)?;
    let target = match checked {
        CheckedDestination::Current { destination, .. } => {
            return Err(ModelsFolderError::new(
                ModelsFolderFailure::Current,
                format!(
                    "{} is the models folder in use",
                    destination.path().display()
                ),
            ));
        }
        CheckedDestination::Default(destination) if chosen.is_some() => {
            return Err(ModelsFolderError::new(
                ModelsFolderFailure::Protected,
                format!(
                    "{} is inside a folder Jarvis guards",
                    destination.path().display()
                ),
            ));
        }
        CheckedDestination::Default(destination) | CheckedDestination::Chosen(destination) => {
            destination
        }
    };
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
    let needed = missing.saturating_add(RESERVE);
    // The temporary files a killed move left there are deleted before the
    // copy: their room counts as free.
    if let Some(free) = free
        && free < needed
        && free.saturating_add(leftovers::size(target.path())) < needed
    {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::DiskFull,
            format!(
                "{} has {free} bytes free, {needed} needed with the reserve",
                probe.display()
            ),
        ));
    }
    if let Some(source) = source
        && fs::symlink_metadata(target.path()).is_ok()
    {
        check_existing(&target, source)?;
    }
    Ok(free)
}

fn check_existing(target: &Destination, source: &Tree) -> Result<(), ModelsFolderError> {
    let destination =
        tree(target.path())?.ok_or_else(|| folder(target.path(), "the destination went away"))?;
    for entry in &source.entries {
        let file = target.file(&entry.relative);
        if let Ok(meta) = fs::symlink_metadata(file.path()) {
            if meta.file_type().is_symlink() {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Symlink,
                    format!("{} is a symbolic link", file.path().display()),
                ));
            }
            if !meta.is_file() {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Conflict,
                    format!("{} is not a file", file.path().display()),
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
                format!("{} differs in size", file.path().display()),
            ));
        }
        for parent in entry.relative.ancestors().skip(1) {
            if parent.is_empty() {
                continue;
            }
            let path = target.path().join(parent);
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
