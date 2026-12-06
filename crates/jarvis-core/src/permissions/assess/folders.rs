//! Rule 1's folders (ADR-0028): whether a canonical path is in Jarvis's
//! data folder or a folder the user forbids, refused, or in a protected
//! folder, asked.

use std::path::{Path, PathBuf};

use caseless::canonical_caseless_match_str;

/// The folders rule 1 checks, canonical.
#[derive(Debug, Clone, Copy)]
pub(in crate::permissions) struct Folders<'a> {
    /// Jarvis's data folder: a path in it is refused, whatever the answer.
    pub(in crate::permissions) data: &'a Path,
    /// The folders the user forbids: a path in one is refused, never asked.
    pub(in crate::permissions) forbidden: &'a [PathBuf],
    /// The protected folders: a path in one is asked, every time.
    pub(in crate::permissions) protected: &'a [PathBuf],
}

/// Where a canonical path is, for rule 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// In Jarvis's data folder: refused.
    Data,
    /// In a folder the user forbids: refused.
    Forbidden,
    /// In a protected folder: asked.
    Protected,
    /// Anywhere else.
    Elsewhere,
}

impl Folders<'_> {
    /// Where `path` is. What is refused is checked first: the data folder,
    /// then the forbidden folders, so a protected folder that holds one of
    /// them does not turn its refusal into a question.
    pub(super) fn place(&self, path: &Path) -> Place {
        if within(path, self.data) {
            Place::Data
        } else if self.forbidden.iter().any(|folder| within(path, folder)) {
            Place::Forbidden
        } else if self.protected.iter().any(|folder| within(path, folder)) {
            Place::Protected
        } else {
            Place::Elsewhere
        }
    }
}

/// Whether `path` is `folder` or inside it, each name compared by the
/// Unicode canonical caseless match (case folding and NFD, Unicode §3.13).
/// Windows and macOS ignore case, and a resolver may keep the case it was
/// given for a path to create (`soft-canonicalize` does for
/// `C:\WINDOWS\new.txt`, JAR-8): comparing case-sensitively let `.SSH`
/// escape `.ssh`. macOS also takes an accent written as one character or
/// as a letter and a combining mark for the same name (JAR-122). On a
/// system that tells them apart, this protects a little more, never less.
fn within(path: &Path, folder: &Path) -> bool {
    let mut components = path.components();
    folder.components().all(|expected| {
        components.next().is_some_and(|component| {
            canonical_caseless_match_str(
                &component.as_os_str().to_string_lossy(),
                &expected.as_os_str().to_string_lossy(),
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(path: &str) -> Place {
        let protected = [PathBuf::from("/real/secret"), PathBuf::from("/data")];
        let forbidden = [PathBuf::from("/real/secret/vault")];
        Folders {
            data: Path::new("/data/jarvis"),
            forbidden: &forbidden,
            protected: &protected,
        }
        .place(Path::new(path))
    }

    #[test]
    fn a_folder_is_matched_whatever_the_case() {
        // A resolver may keep the given case for a path to create, and
        // Windows and macOS ignore it: `/REAL/Secret` is `/real/secret`.
        assert_eq!(place("/REAL/Secret/new.txt"), Place::Protected);
        assert_eq!(place("/DATA/Jarvis/permissions.toml"), Place::Data);
    }

    #[test]
    fn an_accent_composed_or_not_is_the_same_name() {
        // `Café` written with « é » (U+00E9), or with « e » and a combining
        // acute accent (U+0301): macOS takes both for one name.
        let protected = [PathBuf::from("/home/me/Caf\u{e9}")];
        let folders = Folders {
            data: Path::new("/data/jarvis"),
            forbidden: &[],
            protected: &protected,
        };
        assert_eq!(
            folders.place(Path::new("/home/me/CAFE\u{301}/notes.txt")),
            Place::Protected
        );
        assert_eq!(
            folders.place(Path::new("/home/me/Cafe/notes.txt")),
            Place::Elsewhere
        );
    }

    #[test]
    fn a_sibling_with_the_same_prefix_is_not_inside() {
        assert_eq!(place("/real/secrets-not/key"), Place::Elsewhere);
        assert_eq!(place("/data/jarvis-not/key"), Place::Protected);
    }

    #[test]
    fn a_forbidden_folder_wins_over_a_protected_folder_that_holds_it() {
        assert_eq!(place("/real/secret/Vault/key"), Place::Forbidden);
        assert_eq!(place("/real/secret/other"), Place::Protected);
    }

    #[test]
    fn the_data_folder_wins_over_a_protected_folder_that_holds_it() {
        assert_eq!(place("/data/jarvis"), Place::Data);
        assert_eq!(place("/data/other.txt"), Place::Protected);
    }
}
