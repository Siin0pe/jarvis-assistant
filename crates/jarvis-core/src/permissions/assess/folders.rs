//! Rule 1's folders (ADR-0028): whether a canonical path is in Jarvis's
//! data folder or a folder the user forbids, refused, or in a protected
//! folder, asked.
//!
//! Names are compared by the Unicode canonical caseless match (Unicode
//! §3.13): two names match when `NFD(casefold(NFD(name)))` is the same.
//! Windows and macOS ignore case, and a resolver may keep the case it was
//! given for a path to create (`soft-canonicalize` does for
//! `C:\WINDOWS\new.txt`, JAR-8): comparing case-sensitively let `.SSH`
//! escape `.ssh`. macOS also takes an accent written as one character or as
//! a letter and a combining mark for the same name (JAR-122). On a system
//! that tells them apart, this protects a little more, never less.

use std::path::Path;

use caseless::Caseless;
use unicode_normalization::UnicodeNormalization;

/// A canonical folder, each of its names in the form the canonical caseless
/// match compares. Built once, when the settings change: a call only folds
/// its own path, once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::permissions) struct FolderKey(Vec<String>);

impl FolderKey {
    /// The key of `folder`, canonical.
    pub(in crate::permissions) fn new(folder: &Path) -> Self {
        Self(names(folder))
    }

    /// Whether the path of `names` is this folder or inside it.
    fn holds(&self, names: &[String]) -> bool {
        names.starts_with(&self.0)
    }
}

/// The folders rule 1 checks.
#[derive(Debug, Clone, Copy)]
pub(in crate::permissions) struct Folders<'a> {
    /// Jarvis's data folder: a path in it is refused, whatever the answer.
    pub(in crate::permissions) data: &'a FolderKey,
    /// The folders the user forbids: a path in one is refused, never asked.
    pub(in crate::permissions) forbidden: &'a [FolderKey],
    /// The protected folders: a path in one is asked, every time.
    pub(in crate::permissions) protected: &'a [FolderKey],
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
        let names = names(path);
        if self.data.holds(&names) {
            Place::Data
        } else if self.forbidden.iter().any(|folder| folder.holds(&names)) {
            Place::Forbidden
        } else if self.protected.iter().any(|folder| folder.holds(&names)) {
            Place::Protected
        } else {
            Place::Elsewhere
        }
    }
}

/// Each name of `path`, folded.
fn names(path: &Path) -> Vec<String> {
    path.components()
        .map(|name| fold(&name.as_os_str().to_string_lossy()))
        .collect()
}

/// `name` as the canonical caseless match compares it:
/// `NFD(casefold(NFD(name)))`, Unicode D145.
fn fold(name: &str) -> String {
    name.nfd().default_case_fold().nfd().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(folders: &[&str]) -> Vec<FolderKey> {
        folders
            .iter()
            .map(|folder| FolderKey::new(Path::new(folder)))
            .collect()
    }

    fn place(path: &str) -> Place {
        Folders {
            data: &FolderKey::new(Path::new("/data/jarvis")),
            forbidden: &keys(&["/real/secret/vault"]),
            protected: &keys(&["/real/secret", "/data"]),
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
        let folders = Folders {
            data: &FolderKey::new(Path::new("/data/jarvis")),
            forbidden: &[],
            protected: &keys(&["/home/me/Caf\u{e9}"]),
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
    fn the_fold_is_the_canonical_caseless_match() {
        // Same answer as the library's own comparison, on names that need
        // case folding, decomposition or both.
        for (a, b) in [
            ("Stra\u{df}e", "STRASSE"),
            ("Caf\u{e9}", "CAFE\u{301}"),
            ("\u{3a3}\u{3b9}\u{3c3}", "\u{3c3}\u{399}\u{3c2}"),
            ("abc", "abd"),
        ] {
            assert_eq!(
                fold(a) == fold(b),
                caseless::canonical_caseless_match_str(a, b),
                "{a:?} {b:?}"
            );
        }
    }

    #[test]
    fn a_sibling_with_the_same_prefix_is_not_inside() {
        assert_eq!(place("/real/secrets-not/key"), Place::Elsewhere);
        assert_eq!(place("/data/jarvis-not/key"), Place::Protected);
    }

    #[test]
    fn a_folder_itself_is_inside_but_its_parent_is_not() {
        assert_eq!(place("/real/secret"), Place::Protected);
        assert_eq!(place("/real"), Place::Elsewhere);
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
