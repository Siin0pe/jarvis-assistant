//! The rules on a path and a name, whatever the operation.

use std::fs::{self, Metadata};
use std::io::Read as _;
use std::path::{Component, Path};

use jarvis_spoken::spoken;

use crate::error::FilesError;

// One module per system (ADR-0014): whether a `:` is refused in a bare name,
// and whether a rename that changes only the case is let through.
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as system;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
use self::other as system;

/// The largest text written, or compared with what replaces it: 256 KiB,
/// proposed (ADR-0063).
pub const TEXT_MAX_BYTES: u64 = 256 * 1024;

/// The largest file opened, a text or an image: 8 MiB, proposed (ADR-0126).
pub const READ_MAX_BYTES: u64 = 8 * 1024 * 1024;

/// `text` as a path, refused unless absolute and free of `..`.
pub(crate) fn absolute(text: &str) -> Result<&Path, FilesError> {
    let path = Path::new(text);
    let upward = path.components().any(|part| part == Component::ParentDir);
    if !path.is_absolute() || upward {
        return Err(FilesError::NotAbsolute(text.to_owned()));
    }
    Ok(path)
}

/// Entries listed at most, proposed (ADR-0063); also the entries read for
/// the closest names of a missing path.
pub const LIST_MAX: usize = 1_000;

/// Closest paths given at most when a path does not exist, proposed: enough
/// for a model to find a misspelt name, short enough to read in one step.
pub(crate) const NEAR_MAX: usize = 5;

/// What is at `path`, without following it: a link is refused, and a path
/// where nothing is names the closest ones that exist.
pub(crate) fn found(path: &Path) -> Result<Metadata, FilesError> {
    let metadata = fs::symlink_metadata(path).map_err(|err| missing_or(path, err))?;
    if metadata.is_symlink() {
        return Err(FilesError::Link(path.to_owned()));
    }
    Ok(metadata)
}

/// The error for `err` at `path`: [`FilesError::Missing`] with the closest
/// paths when nothing is there, the system's reason otherwise.
pub(crate) fn missing_or(path: &Path, err: std::io::Error) -> FilesError {
    if err.kind() == std::io::ErrorKind::NotFound {
        return FilesError::Missing {
            path: path.to_owned(),
            near: near(path),
        };
    }
    FilesError::io(path)(err)
}

/// The paths of the nearest existing folder above `path` whose names are
/// closest to the first missing name as it is heard, best first, at most
/// [`NEAR_MAX`]: one level of names, as `files.list` gives them. The folder
/// itself when no name is close.
fn near(path: &Path) -> Vec<String> {
    let mut wanted = path;
    let mut folder = path.parent();
    while let Some(parent) = folder {
        if fs::symlink_metadata(parent).is_ok_and(|found| found.is_dir()) {
            break;
        }
        wanted = parent;
        folder = parent.parent();
    }
    let (Some(folder), Some(name)) = (folder, wanted.file_name()) else {
        return Vec::new();
    };
    let name = spoken(&name.to_string_lossy());
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut close: Vec<(usize, String)> = entries
        .take(LIST_MAX)
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let entry_name = entry.file_name().to_string_lossy().into_owned();
            let distance = closeness(&name, &spoken(&entry_name))?;
            Some((distance, entry_name))
        })
        .collect();
    close.sort();
    if close.is_empty() {
        return vec![folder.display().to_string()];
    }
    close
        .into_iter()
        .take(NEAR_MAX)
        .map(|(_distance, entry)| folder.join(entry).display().to_string())
        .collect()
}

/// How far `found` is from `wanted`, both [`jarvis_spoken::spoken`], when it is close
/// enough to offer: one holds the other, or at most a third of the letters
/// differ (two at least, for a short name).
fn closeness(wanted: &str, found: &str) -> Option<usize> {
    if wanted.is_empty() || found.is_empty() {
        return None;
    }
    if found.contains(wanted) || wanted.contains(found) {
        return Some(found.len().abs_diff(wanted.len()).min(1));
    }
    let distance = strsim::levenshtein(wanted, found);
    (distance <= (wanted.chars().count() / 3).max(2)).then_some(distance)
}

/// [`free`] for the target of a rename or a move of `source`, which Windows
/// also finds under its own name in another case. Elsewhere it stays refused:
/// on a Linux volume that ignores case, the exclusive rename that follows
/// refuses it too, after the earlier renames of a batch were done.
pub(crate) fn free_for(source: &Path, target: &Path) -> Result<(), FilesError> {
    match free(target) {
        Err(FilesError::Exists(_))
            if system::CASE_ONLY_RENAME && only_case_differs(source, target)? =>
        {
            Ok(())
        }
        other => other,
    }
}

/// Whether what was found at `target` is `source` itself: the same folder, the
/// same name but for its case, and no entry spelled as `target`'s. The folder
/// is read rather than the file identities compared, which a hard link shares
/// and which follows a link.
fn only_case_differs(source: &Path, target: &Path) -> Result<bool, FilesError> {
    let (Some(from), Some(to)) = (source.parent(), target.parent()) else {
        return Ok(false);
    };
    let (Some(old), Some(new)) = (source.file_name(), target.file_name()) else {
        return Ok(false);
    };
    if old.to_string_lossy().to_lowercase() != new.to_string_lossy().to_lowercase()
        || !same_file::is_same_file(from, to).map_err(FilesError::io(to))?
    {
        return Ok(false);
    }
    for entry in fs::read_dir(to).map_err(FilesError::io(to))? {
        if entry.map_err(FilesError::io(to))?.file_name() == new {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Refuses a `path` where anything is, a dangling link included.
fn free(path: &Path) -> Result<(), FilesError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(FilesError::Exists(path.to_owned())),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(FilesError::io(path)(err)),
    }
}

/// A bare file name. Separators are refused on every system, and so is a
/// trailing dot or space, which Windows drops (`.. ` would become `..`).
/// Windows also refuses a `:`, which makes the name a drive or a stream.
pub(crate) fn name(text: &str) -> Result<&str, FilesError> {
    let refused = text.is_empty()
        || text.ends_with(['.', ' '])
        || text.contains(['/', '\\', '\0'])
        || system::refuses(text);
    if refused {
        return Err(FilesError::NotAName(text.to_owned()));
    }
    Ok(text)
}

/// Verifies that the opened `handle` still refers to the same regular,
/// non-symlink file at `path` by comparing its OS file identity via
/// `same-file` (volume serial + file index on Windows, device + inode on Unix).
fn verify_same_regular_file(handle: &same_file::Handle, path: &Path) -> Result<(), FilesError> {
    let opened = handle.as_file().metadata().map_err(FilesError::io(path))?;
    if !opened.is_file() {
        return Err(FilesError::NotAFile(path.to_owned()));
    }
    let after = found(path)?;
    if !after.is_file() {
        return Err(FilesError::NotAFile(path.to_owned()));
    }
    let current = same_file::Handle::from_path(path).map_err(FilesError::io(path))?;
    if handle != &current {
        return Err(FilesError::Link(path.to_owned()));
    }
    Ok(())
}

/// A regular file opened to be read, still the one its path named.
pub(crate) struct Opened<'a> {
    handle: same_file::Handle,
    path: &'a Path,
}

impl<'a> Opened<'a> {
    /// Opens the regular file at `path`, which is no link.
    pub(crate) fn at(path: &'a Path) -> Result<Self, FilesError> {
        // Checked before opening: opening a pipe would wait for its writer.
        let before = found(path)?;
        if !before.is_file() {
            return Err(FilesError::NotAFile(path.to_owned()));
        }
        let file = fs::File::open(path).map_err(FilesError::io(path))?;
        let handle = same_file::Handle::from_file(file).map_err(FilesError::io(path))?;
        verify_same_regular_file(&handle, path)?;
        Ok(Self { handle, path })
    }

    /// All of its bytes, at most `max`.
    pub(crate) fn whole(self, max: u64) -> Result<Vec<u8>, FilesError> {
        // The bound is on what is read, not on a length that may change.
        let mut bytes = Vec::new();
        self.handle
            .as_file()
            .take(max + 1)
            .read_to_end(&mut bytes)
            .map_err(FilesError::io(self.path))?;
        if bytes.len() as u64 > max {
            return Err(FilesError::TooLarge {
                path: self.path.to_owned(),
                max,
            });
        }
        Ok(bytes)
    }
}

/// The text of the regular file at `path`, of at most [`TEXT_MAX_BYTES`].
pub(crate) fn text(path: &Path) -> Result<String, FilesError> {
    String::from_utf8(Opened::at(path)?.whole(TEXT_MAX_BYTES)?)
        .map_err(|_not_utf8| FilesError::NotText(path.to_owned()))
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use super::free;
    use super::{
        FilesError, TEXT_MAX_BYTES, absolute, found, fs, name, text, verify_same_regular_file,
    };

    #[test]
    fn a_name_is_never_a_path() {
        for refused in ["", ".", "..", ".. ", "a.", "a ", "a/b", "a\\b", "a\0b"] {
            assert!(
                matches!(name(refused), Err(FilesError::NotAName(_))),
                "{refused:?}"
            );
        }
        assert_eq!(name(".env").ok(), Some(".env"));
    }

    #[test]
    fn a_relative_or_upward_path_is_refused() {
        let dir = tempfile::tempdir().expect("a folder");
        let upward = dir.path().join("..").join("x");
        assert!(matches!(
            absolute("notes.txt"),
            Err(FilesError::NotAbsolute(_))
        ));
        assert!(matches!(
            absolute(&upward.to_string_lossy()),
            Err(FilesError::NotAbsolute(_))
        ));
        assert!(absolute(&dir.path().to_string_lossy()).is_ok());
    }

    #[test]
    fn a_file_over_the_limit_or_not_text_is_not_read() {
        let dir = tempfile::tempdir().expect("a folder");
        let big = dir.path().join("big");
        let length = usize::try_from(TEXT_MAX_BYTES).expect("small") + 1;
        fs::write(&big, "a".repeat(length)).expect("written");
        assert!(matches!(text(&big), Err(FilesError::TooLarge { .. })));
        let binary = dir.path().join("binary");
        fs::write(&binary, [0xff, 0xfe]).expect("written");
        assert!(matches!(text(&binary), Err(FilesError::NotText(_))));
        assert!(matches!(text(dir.path()), Err(FilesError::NotAFile(_))));
    }

    #[test]
    fn a_missing_path_names_the_closest_ones_that_exist() {
        let dir = tempfile::tempdir().expect("a folder");
        fs::create_dir(dir.path().join("Rapports")).expect("created");
        fs::create_dir(dir.path().join("Photos")).expect("created");
        fs::write(dir.path().join("budget.txt"), "").expect("written");
        let misspelt = dir.path().join("Raports").join("2026");
        let Err(FilesError::Missing { near, .. }) = found(&misspelt) else {
            panic!("not reported missing");
        };
        assert_eq!(near, [dir.path().join("Rapports").display().to_string()]);
        let Err(FilesError::Missing { near, .. }) = found(&dir.path().join("zzzzzzzz")) else {
            panic!("not reported missing");
        };
        assert_eq!(near, [dir.path().display().to_string()]);
        let message = text(&dir.path().join("budget"))
            .expect_err("missing")
            .to_string();
        assert!(message.contains("budget.txt"), "{message}");
    }

    #[test]
    fn a_dictated_name_is_offered_the_real_one_first_and_never_taken() {
        let dir = tempfile::tempdir().expect("a folder");
        for folder in [
            "jarvis",
            "jarvis-assistant",
            "Été_2026",
            "E\u{301}tude-1",
            "Œuvres-complètes",
        ] {
            fs::create_dir(dir.path().join(folder)).expect("created");
        }
        fs::write(dir.path().join("compte-rendu.txt"), "").expect("written");
        for (dictated, real) in [
            ("Jarvis assistant", "jarvis-assistant"),
            ("jarvis_assistant", "jarvis-assistant"),
            ("ete 2026", "Été_2026"),
            ("étude 1", "E\u{301}tude-1"),
            ("oeuvres completes", "Œuvres-complètes"),
            ("Compte rendu.txt", "compte-rendu.txt"),
        ] {
            let Err(FilesError::Missing { near, .. }) = found(&dir.path().join(dictated)) else {
                panic!("{dictated} was taken for another name");
            };
            let real = dir.path().join(real).display().to_string();
            assert_eq!(near.first(), Some(&real), "{dictated}");
        }
    }

    #[test]
    fn two_names_heard_alike_are_both_offered() {
        let dir = tempfile::tempdir().expect("a folder");
        for folder in ["mes-notes", "mes_notes"] {
            fs::create_dir(dir.path().join(folder)).expect("created");
        }
        let Err(FilesError::Missing { near, .. }) = found(&dir.path().join("mes notes")) else {
            panic!("one of the two was taken");
        };
        let both = ["mes-notes", "mes_notes"].map(|name| dir.path().join(name));
        assert_eq!(near, both.map(|path| path.display().to_string()));
    }

    #[test]
    fn a_swapped_file_is_refused_after_open() {
        let dir = tempfile::tempdir().expect("a folder");
        let first = dir.path().join("first.txt");
        let second = dir.path().join("second.txt");
        fs::write(&first, "same!").expect("written");
        fs::write(&second, "other").expect("written");

        let opened =
            same_file::Handle::from_file(fs::File::open(&first).expect("open")).expect("handle");
        assert!(verify_same_regular_file(&opened, &first).is_ok());
        // Different OS file identity despite identical size and file attributes.
        assert!(matches!(
            verify_same_regular_file(&opened, &second),
            Err(FilesError::Link(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_never_followed() {
        let dir = tempfile::tempdir().expect("a folder");
        let target = dir.path().join("target");
        fs::write(&target, "secret").expect("written");
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&target, &link).expect("linked");
        assert!(matches!(text(&link), Err(FilesError::Link(_))));
        assert!(matches!(free(&link), Err(FilesError::Exists(_))));
    }
}
