//! Checking a models folder destination (ADR-0128, ADR-0129): deriving the
//! target (`Jarvis/models`), refusing symbolic links on the path, checking
//! overlap with the folder in use and Jarvis's guarded folders, and telling
//! whether the destination is the current folder, the default folder or a
//! new chosen one. Both the move adapter and the first-launch screen call
//! [`check_destination`]; each decides whether [`CheckedDestination::Current`]
//! and [`CheckedDestination::Default`] are accepted or refused.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use jarvis_protocol::{ModelsFolderError, ModelsFolderFailure};

use super::folders::{CurrentFolder, DefaultFolder, Destination};
use super::io::{failure_io, folder, inside, resolve_path, same_path, target};

/// Where a checked destination lands relative to the folder in use and the
/// default `<data>/models/` folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckedDestination {
    /// The models folder already in use; `is_default` is `true` when it is
    /// also the default `<data>/models/` folder.
    Current {
        /// The destination folder.
        destination: Destination,
        /// Whether the folder in use is also the default folder.
        is_default: bool,
    },
    /// The default `<data>/models/` folder, when another folder is in use.
    Default(Destination),
    /// A chosen `<chosen>/Jarvis/models` folder, outside the folder in use
    /// and Jarvis's guarded folders.
    Chosen(Destination),
}

impl CheckedDestination {
    /// The destination folder, whichever variant matched.
    #[must_use]
    pub fn destination(&self) -> &Destination {
        match self {
            Self::Current { destination, .. }
            | Self::Default(destination)
            | Self::Chosen(destination) => destination,
        }
    }
}

/// Checks `chosen` (a folder the user picked, or `None` for the default
/// `<data>/models/`) against `current`, `default` and Jarvis's `forbidden`
/// folders (data and installation folders):
///
/// 1. Derives the target through
///    [`ModelsFolder::for_chosen`](jarvis_protocol::ModelsFolder::for_chosen)
///    when `chosen` is `Some`, or uses `default` when `None`.
/// 2. Refuses symbolic links on `chosen`, its `Jarvis` parent, the target
///    itself, and the first existing ancestor above the target; refuses a
///    non-directory at those places.
/// 3. Tells [`CheckedDestination::Current`] first, then refuses any overlap
///    with `current` ([`ModelsFolderFailure::Protected`]), then tells
///    [`CheckedDestination::Default`], then refuses a destination inside or
///    holding any folder of `forbidden` ([`ModelsFolderFailure::Protected`]).
///
/// Paths are resolved with `soft-canonicalize` and compared by the Unicode
/// canonical caseless match (`caseless`) and system identity (`same-file`).
///
/// # Errors
///
/// [`ModelsFolderFailure::Invalid`], [`ModelsFolderFailure::Symlink`],
/// [`ModelsFolderFailure::Conflict`], [`ModelsFolderFailure::Folder`],
/// [`ModelsFolderFailure::ReadOnly`] or [`ModelsFolderFailure::Protected`].
pub fn check_destination(
    current: &CurrentFolder,
    default: &DefaultFolder,
    forbidden: &[PathBuf],
    chosen: Option<&str>,
) -> Result<CheckedDestination, ModelsFolderError> {
    check_with_probe(current, default, forbidden, chosen).map(|(checked, _probe)| checked)
}

/// Like [`check_destination`], also returning the first existing ancestor
/// above the target so the move check can probe writability and free space
/// without walking the path twice.
pub(super) fn check_with_probe(
    current: &CurrentFolder,
    default: &DefaultFolder,
    forbidden: &[PathBuf],
    chosen: Option<&str>,
) -> Result<(CheckedDestination, PathBuf), ModelsFolderError> {
    let dest = target(default, chosen)
        .map_err(|reason| ModelsFolderError::new(ModelsFolderFailure::Invalid, reason))?;
    if let Some(raw) = chosen {
        check_chosen_links(raw, &dest)?;
    }
    let probe = existing_ancestor(&dest)?;
    let canonical_target = resolve_path(dest.path());
    let canonical_current = resolve_path(current.path());
    let canonical_default = resolve_path(default.path());
    if same_path(&canonical_target, &canonical_current) {
        return Ok((
            CheckedDestination::Current {
                is_default: same_path(&canonical_target, &canonical_default),
                destination: dest,
            },
            probe,
        ));
    }
    if inside(&canonical_target, &canonical_current)
        || inside(&canonical_current, &canonical_target)
    {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Protected,
            format!(
                "{} overlaps the models folder in use",
                dest.path().display()
            ),
        ));
    }
    if same_path(&canonical_target, &canonical_default) {
        return Ok((CheckedDestination::Default(dest), probe));
    }
    if forbidden.iter().any(|guarded| {
        let canonical = resolve_path(guarded);
        same_path(&canonical_target, &canonical)
            || inside(&canonical_target, &canonical)
            || inside(&canonical, &canonical_target)
    }) {
        return Err(ModelsFolderError::new(
            ModelsFolderFailure::Protected,
            format!("{} is inside a folder Jarvis guards", dest.path().display()),
        ));
    }
    Ok((CheckedDestination::Chosen(dest), probe))
}

fn check_chosen_links(raw: &str, dest: &Destination) -> Result<(), ModelsFolderError> {
    // Normalised from components so a trailing separator never makes
    // `symlink_metadata` follow a link it must refuse.
    let chosen: PathBuf = Path::new(raw).components().collect();
    if chosen != dest.path() {
        match fs::symlink_metadata(&chosen) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(ModelsFolderError::new(
                    ModelsFolderFailure::Symlink,
                    format!("{} is a symbolic link", chosen.display()),
                ));
            }
            Ok(meta) if !meta.is_dir() => {
                return Err(folder(&chosen, "is not a folder"));
            }
            Ok(_) => {}
            Err(err) if err.kind() == io::ErrorKind::NotFound => {}
            Err(err) => return Err(failure_io(&chosen, &err)),
        }
    }
    if let Some(jarvis) = dest.path().parent() {
        check_folder_entry(jarvis)?;
    }
    check_folder_entry(dest.path())
}

fn check_folder_entry(path: &Path) -> Result<(), ModelsFolderError> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(ModelsFolderError::new(
            ModelsFolderFailure::Symlink,
            format!("{} is a symbolic link", path.display()),
        )),
        Ok(meta) if !meta.is_dir() => Err(ModelsFolderError::new(
            ModelsFolderFailure::Conflict,
            format!("{} is not a folder", path.display()),
        )),
        Ok(_) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(failure_io(path, &err)),
    }
}

fn existing_ancestor(target: &Destination) -> Result<PathBuf, ModelsFolderError> {
    for ancestor in target.path().ancestors() {
        match fs::symlink_metadata(ancestor) {
            Ok(meta) if meta.is_dir() => return Ok(ancestor.to_path_buf()),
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
    Err(folder(
        target.path(),
        "no existing folder above the destination",
    ))
}

#[cfg(test)]
mod tests {
    use super::{
        CheckedDestination, CurrentFolder, DefaultFolder, Destination, ModelsFolderFailure,
        check_destination, fs,
    };

    #[test]
    fn a_folder_inside_the_current_models_folder_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data").join("Jarvis");
        let default = DefaultFolder::new(data.join("models"));
        let current = CurrentFolder::new(temp.path().join("disk").join("Jarvis").join("models"));
        let nested = current.path().join("x");
        fs::create_dir_all(&nested).unwrap();

        let error = check_destination(
            &current,
            &default,
            std::slice::from_ref(&data),
            Some(nested.to_str().unwrap()),
        )
        .unwrap_err();
        assert_eq!(error.failure, ModelsFolderFailure::Protected);
    }

    #[test]
    fn tells_current_default_and_chosen_apart() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("Jarvis");
        let default = DefaultFolder::new(data.join("models"));
        let disk = temp.path().join("disk");
        let current = CurrentFolder::new(disk.join("Jarvis").join("models"));
        let other = temp.path().join("other");
        fs::create_dir_all(current.path()).unwrap();
        fs::create_dir_all(&other).unwrap();
        let forbidden = vec![data];

        let disk_path = disk.to_str().unwrap();
        let root_path = temp.path().to_str().unwrap();
        let other_path = other.to_str().unwrap();

        assert_eq!(
            check_destination(&current, &default, &forbidden, Some(disk_path)).unwrap(),
            CheckedDestination::Current {
                destination: Destination::new(current.path()),
                is_default: false,
            }
        );
        assert_eq!(
            check_destination(&current, &default, &forbidden, Some(root_path)).unwrap(),
            CheckedDestination::Default(Destination::new(default.path()))
        );
        assert_eq!(
            check_destination(&current, &default, &forbidden, Some(other_path)).unwrap(),
            CheckedDestination::Chosen(Destination::new(other.join("Jarvis").join("models")))
        );

        let at_default = CurrentFolder::new(default.path());
        assert_eq!(
            check_destination(&at_default, &default, &forbidden, Some(root_path)).unwrap(),
            CheckedDestination::Current {
                destination: Destination::new(default.path()),
                is_default: true,
            }
        );
    }

    #[test]
    fn guarded_folders_match_with_unicode_case_and_accents() {
        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("Caf\u{e9}").join("Jarvis");
        let default = DefaultFolder::new(data.join("models"));
        let current = CurrentFolder::new(default.path());
        let inside = temp.path().join("CAFE\u{301}").join("Jarvis").join("other");

        let error = check_destination(
            &current,
            &default,
            std::slice::from_ref(&data),
            Some(inside.to_str().unwrap()),
        )
        .unwrap_err();
        assert_eq!(error.failure, ModelsFolderFailure::Protected);
    }

    #[cfg(unix)]
    #[test]
    fn links_at_chosen_or_jarvis_are_refused_even_when_target_exists() {
        use std::os::unix::fs::symlink;

        let temp = tempfile::tempdir().unwrap();
        let data = temp.path().join("data").join("Jarvis");
        let default = DefaultFolder::new(data.join("models"));
        let current = CurrentFolder::new(default.path());
        let real = temp.path().join("real");
        fs::create_dir_all(real.join("Jarvis").join("models")).unwrap();

        let linked_chosen = temp.path().join("linked");
        symlink(&real, &linked_chosen).unwrap();
        let error = check_destination(
            &current,
            &default,
            &[],
            Some(linked_chosen.to_str().unwrap()),
        )
        .unwrap_err();
        assert_eq!(error.failure, ModelsFolderFailure::Symlink);

        let with_jarvis_link = temp.path().join("with-jarvis-link");
        fs::create_dir_all(&with_jarvis_link).unwrap();
        symlink(real.join("Jarvis"), with_jarvis_link.join("Jarvis")).unwrap();
        let error = check_destination(
            &current,
            &default,
            &[],
            Some(with_jarvis_link.to_str().unwrap()),
        )
        .unwrap_err();
        assert_eq!(error.failure, ModelsFolderFailure::Symlink);
    }
}
