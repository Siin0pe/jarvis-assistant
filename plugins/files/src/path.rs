//! The rules on a path and a name, whatever the operation.

use std::fs::{self, Metadata};
use std::io::Read as _;
use std::path::{Component, Path};

use crate::error::FilesError;

// One module per system (ADR-0014): whether a `:` is refused in a bare name.
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as system;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
use self::other as system;

/// The largest file read, written or compared: 256 KiB, proposed (ADR-0063).
pub const READ_MAX_BYTES: u64 = 256 * 1024;

/// `text` as a path, refused unless absolute and free of `..`.
pub(crate) fn absolute(text: &str) -> Result<&Path, FilesError> {
    let path = Path::new(text);
    let upward = path.components().any(|part| part == Component::ParentDir);
    if !path.is_absolute() || upward {
        return Err(FilesError::NotAbsolute(text.to_owned()));
    }
    Ok(path)
}

/// What is at `path`, without following it: a link is refused.
pub(crate) fn found(path: &Path) -> Result<Metadata, FilesError> {
    let metadata = fs::symlink_metadata(path).map_err(FilesError::io(path))?;
    if metadata.is_symlink() {
        return Err(FilesError::Link(path.to_owned()));
    }
    Ok(metadata)
}

/// Refuses a `path` where anything is, a dangling link included.
pub(crate) fn free(path: &Path) -> Result<(), FilesError> {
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

/// The text of the regular file at `path`, of at most [`READ_MAX_BYTES`].
pub(crate) fn text(path: &Path) -> Result<String, FilesError> {
    // Checked before opening: opening a pipe would wait for its writer.
    if !found(path)?.is_file() {
        return Err(FilesError::NotAFile(path.to_owned()));
    }
    let file = fs::File::open(path).map_err(FilesError::io(path))?;
    let mut bytes = Vec::new();
    // The bound is on what is read, not on a length that may change.
    file.take(READ_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(FilesError::io(path))?;
    if bytes.len() as u64 > READ_MAX_BYTES {
        return Err(FilesError::TooLarge(path.to_owned()));
    }
    String::from_utf8(bytes).map_err(|_not_utf8| FilesError::NotText(path.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let length = usize::try_from(READ_MAX_BYTES).expect("small") + 1;
        fs::write(&big, "a".repeat(length)).expect("written");
        assert!(matches!(text(&big), Err(FilesError::TooLarge(_))));
        let binary = dir.path().join("binary");
        fs::write(&binary, [0xff, 0xfe]).expect("written");
        assert!(matches!(text(&binary), Err(FilesError::NotText(_))));
        assert!(matches!(text(dir.path()), Err(FilesError::NotAFile(_))));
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
