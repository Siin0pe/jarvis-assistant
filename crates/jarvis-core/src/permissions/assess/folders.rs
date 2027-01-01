//! Rule 1's folders (ADR-0240): whether a canonical path is in Jarvis's
//! data folder, its installation folder (ADR-0240) or a folder the user
//! forbids, refused, or in a protected folder, asked. A call that changes something is judged the same way on a
//! folder that holds one of them, as deleting or moving it takes them along
//! (ADR-0240).
//!
//! Names are compared by the Unicode canonical caseless match (Unicode
//! §3.13): two names match when `NFD(casefold(NFD(name)))` is the same.
//! Windows and macOS ignore case, and a resolver may keep the case it was
//! given for a path to create (`soft-canonicalize` does for
//! `C:\WINDOWS\new.txt`): a case-sensitive comparison would let `.SSH`
//! escape `.ssh`. macOS also takes an accent written as one character or as
//! a letter and a combining mark for the same name. On a system
//! that tells them apart, this protects a little more, never less.

use std::path::Path;

use caseless::Caseless;
use jarvis_protocol::ToolRules;
use unicode_normalization::UnicodeNormalization;

/// A canonical folder, each of its names in the form the canonical caseless
/// match compares. Built once, when the settings change: a call only folds
/// its own path, once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::permissions) struct FolderKey {
    /// Its names, folded.
    names: Vec<String>,
    /// The folder as the card says it.
    shown: String,
}

impl FolderKey {
    /// The key of `folder`, canonical.
    pub(in crate::permissions) fn new(folder: &Path) -> Self {
        Self {
            names: names(folder),
            shown: folder.display().to_string(),
        }
    }

    /// Whether the path of `names` is this folder or inside it.
    fn contains(&self, names: &[String]) -> bool {
        names.starts_with(&self.names)
    }

    /// Whether this folder is the path of `names` or inside it.
    fn is_under(&self, names: &[String]) -> bool {
        self.names.starts_with(names)
    }
}

/// The folders rule 1 checks, and whether one may be deleted filled.
#[derive(Debug, Clone, Copy)]
pub(in crate::permissions) struct Folders<'a> {
    /// Jarvis's data folder: a path in it is refused, whatever the answer.
    pub(in crate::permissions) data: &'a FolderKey,
    /// Jarvis's models folder: refused like the data folder, even absent
    /// (ADR-0243).
    pub(in crate::permissions) models: &'a FolderKey,
    /// The installation's folders, where the programs and the plugins'
    /// manifests read at the next start are: refused like the data folder
    /// (ADR-0240).
    pub(in crate::permissions) installation: &'a [FolderKey],
    /// The folders the user forbids: a path in one is refused, never asked.
    pub(in crate::permissions) forbidden: &'a [FolderKey],
    /// The protected folders: a path in one is asked, every time.
    pub(in crate::permissions) protected: &'a [FolderKey],
    /// The files and folders the system or a shell runs by itself: a change
    /// to one is asked, every time; reading one is not ([`Self::for_tool`]).
    pub(in crate::permissions) startup: &'a [FolderKey],
    /// Whether the user lets Jarvis delete a folder that is not empty
    /// (`PermissionSettings::folder_deletion`, ADR-0239).
    pub(in crate::permissions) filled_deletion: bool,
}

/// Where a canonical path is, for rule 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// Refused with no question: in `name`, or (`holds`) a change to a
    /// folder that holds `name`.
    Refused {
        /// Whether the path is a parent taking `name` along, rather than inside `name`.
        holds: bool,
        /// The refused folder as the refusal reason names it.
        name: &'static str,
    },
    /// In a protected folder: asked.
    Protected,
    /// A change to a folder that holds a protected one, or a read of it that
    /// is not shallow: asked, and the card names it
    /// ([`Folders::held_protected`]).
    HoldsProtected,
    /// Anywhere else.
    Elsewhere,
}

impl<'a> Folders<'a> {
    /// These folders as a call under `policy` is judged: what runs at
    /// startup holds no secret, so only a tool that changes something is
    /// asked about it. A search of the documents, which hold `PowerShell`'s
    /// profiles, shows no card.
    pub(super) fn for_tool(self, policy: &ToolRules) -> Self {
        Self {
            startup: if policy.reads_only() {
                &[]
            } else {
                self.startup
            },
            ..self
        }
    }

    /// What is asked about, every time.
    fn asked(&self) -> impl Iterator<Item = &'a FolderKey> {
        self.protected.iter().chain(self.startup)
    }

    /// Where `path` is, for a call that `changes` something or only reads.
    /// What is refused is checked first: the data and models folders, the
    /// installation folders, then the forbidden folders, so a protected
    /// folder that holds one of them, or is held with one of them, does not
    /// turn its refusal into a question.
    pub(super) fn place(&self, path: &Path, changes: bool) -> Place {
        let names = names(path);
        let contains = |folder: &FolderKey| folder.contains(&names);
        let takes = |folder: &FolderKey| changes && folder.is_under(&names);
        let refused: [(&[FolderKey], &'static str); 4] = [
            (std::slice::from_ref(self.data), "Jarvis's data folder"),
            (std::slice::from_ref(self.models), "Jarvis's models folder"),
            (self.installation, "Jarvis's installation folder"),
            (self.forbidden, "a folder the user forbids"),
        ];
        // Every « inside » check comes before every « holds » check: a path
        // inside a refused folder is refused for that folder even when it
        // also holds another.
        if let Some(&(_, name)) = refused
            .iter()
            .find(|(folders, _)| folders.iter().any(contains))
        {
            return Place::Refused { holds: false, name };
        }
        if let Some(&(_, name)) = refused
            .iter()
            .find(|(folders, _)| folders.iter().any(takes))
        {
            return Place::Refused { holds: true, name };
        }
        if self.asked().any(contains) {
            Place::Protected
        } else if self.asked().any(takes) {
            Place::HoldsProtected
        } else {
            Place::Elsewhere
        }
    }
}

impl Folders<'_> {
    /// The protected folders `path` holds, as the card says them: what a
    /// change to `path` takes along, or a read that is not shallow could
    /// return.
    pub(super) fn held_protected(&self, path: &Path) -> Vec<&str> {
        let names = names(path);
        self.asked()
            .filter(|folder| folder.is_under(&names))
            .map(|folder| folder.shown.as_str())
            .collect()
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
    use super::{FolderKey, Folders, Path, Place, fold};

    const DATA: &str = "Jarvis's data folder";
    const MODELS: &str = "Jarvis's models folder";
    const INSTALLATION: &str = "Jarvis's installation folder";
    const FORBIDDEN: &str = "a folder the user forbids";

    const fn inside(name: &'static str) -> Place {
        Place::Refused { holds: false, name }
    }

    const fn holds(name: &'static str) -> Place {
        Place::Refused { holds: true, name }
    }

    fn keys(folders: &[&str]) -> Vec<FolderKey> {
        folders
            .iter()
            .map(|folder| FolderKey::new(Path::new(folder)))
            .collect()
    }

    fn place(path: &str) -> Place {
        Folders {
            data: &FolderKey::new(Path::new("/data/jarvis")),
            models: &FolderKey::new(Path::new("/models/Jarvis/models")),
            installation: &keys(&["/apps/jarvis"]),
            forbidden: &keys(&["/real/secret/vault"]),
            protected: &keys(&["/real/secret", "/data"]),
            startup: &[],
            filled_deletion: false,
        }
        .place(Path::new(path), false)
    }

    /// `place` for a call that changes something.
    fn change(path: &str) -> Place {
        Folders {
            data: &FolderKey::new(Path::new("/home/me/app/jarvis")),
            models: &FolderKey::new(Path::new("/models/Jarvis/models")),
            installation: &keys(&["/apps/jarvis"]),
            forbidden: &keys(&["/home/me/docs/vault"]),
            protected: &keys(&["/home/me/.ssh", "/home/me/docs"]),
            startup: &[],
            filled_deletion: false,
        }
        .place(Path::new(path), true)
    }

    #[test]
    fn a_folder_is_matched_whatever_the_case() {
        // A resolver may keep the given case for a path to create, and
        // Windows and macOS ignore it: `/REAL/Secret` is `/real/secret`.
        assert_eq!(place("/REAL/Secret/new.txt"), Place::Protected);
        assert_eq!(place("/DATA/Jarvis/permissions.toml"), inside(DATA));
    }

    #[test]
    fn an_accent_composed_or_not_is_the_same_name() {
        // `Café` written with « é » (U+00E9), or with « e » and a combining
        // acute accent (U+0301): macOS takes both for one name.
        let folders = Folders {
            data: &FolderKey::new(Path::new("/data/jarvis")),
            models: &FolderKey::new(Path::new("/models/Jarvis/models")),
            installation: &[],
            forbidden: &[],
            protected: &keys(&["/home/me/Caf\u{e9}"]),
            startup: &[],
            filled_deletion: false,
        };
        assert_eq!(
            folders.place(Path::new("/home/me/CAFE\u{301}/notes.txt"), false),
            Place::Protected
        );
        assert_eq!(
            folders.place(Path::new("/home/me/Cafe/notes.txt"), false),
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
        assert_eq!(place("/real/secret/Vault/key"), inside(FORBIDDEN));
        assert_eq!(place("/real/secret/other"), Place::Protected);
    }

    #[test]
    fn the_data_folder_wins_over_a_protected_folder_that_holds_it() {
        assert_eq!(place("/data/jarvis"), inside(DATA));
        assert_eq!(place("/data/other.txt"), Place::Protected);
    }

    #[test]
    fn a_change_to_a_folder_that_holds_a_guarded_one_is_seen() {
        // The data folder first, whatever else the folder holds.
        assert_eq!(change("/home/me"), holds(DATA));
        assert_eq!(change("/HOME/Me/APP"), holds(DATA));
        assert_eq!(change("/"), holds(DATA));
        // `/home/me/docs` is protected, but takes the forbidden vault along.
        assert_eq!(change("/home/me/Docs"), holds(FORBIDDEN));
        assert_eq!(change("/home/me/docs/other"), Place::Protected);
        assert_eq!(change("/home/me/.SSH"), Place::Protected);
        // A sibling whose name only starts the same holds nothing.
        assert_eq!(change("/home/me/ap"), Place::Elsewhere);
        assert_eq!(change("/home/me/music"), Place::Elsewhere);
    }

    #[test]
    fn a_change_to_a_folder_that_holds_only_a_protected_one_is_asked() {
        let folders = Folders {
            data: &FolderKey::new(Path::new("/data/jarvis")),
            models: &FolderKey::new(Path::new("/models/Jarvis/models")),
            installation: &[],
            forbidden: &[],
            protected: &keys(&["/home/me/Caf\u{e9}/keys"]),
            startup: &[],
            filled_deletion: false,
        };
        let parent = Path::new("/home/me/CAFE\u{301}");
        assert_eq!(folders.place(parent, true), Place::HoldsProtected);
        assert_eq!(folders.place(parent, false), Place::Elsewhere);
        assert_eq!(folders.held_protected(parent), ["/home/me/Caf\u{e9}/keys"]);
    }

    #[test]
    fn the_installation_folder_is_refused_like_the_data_folder() {
        // A manifest there is read at the next start: whoever writes it
        // chooses what runs without a card (ADR-0237, ADR-0240).
        assert_eq!(
            place("/Apps/JARVIS/plugins/files/jarvis-plugin.toml"),
            inside(INSTALLATION)
        );
        assert_eq!(place("/apps/jarvis"), inside(INSTALLATION));
        assert_eq!(change("/apps"), holds(INSTALLATION));
        assert_eq!(change("/"), holds(DATA));
        // A sibling whose name only starts the same is elsewhere.
        assert_eq!(place("/apps/jarvis-old/notes.txt"), Place::Elsewhere);
        // Reading the folder that holds it stays allowed.
        assert_eq!(place("/apps"), Place::Elsewhere);
    }

    #[test]
    fn reading_a_folder_that_holds_a_guarded_one_stays_allowed() {
        assert_eq!(place("/data"), Place::Protected);
        assert_eq!(place("/real"), Place::Elsewhere);
        assert_eq!(place("/"), Place::Elsewhere);
    }

    #[test]
    fn the_models_folder_is_refused_like_the_data_folder_even_when_absent() {
        let folders = Folders {
            data: &FolderKey::new(Path::new("/data/jarvis")),
            models: &FolderKey::new(Path::new("/mnt/usb/Jarvis/models")),
            installation: &[],
            forbidden: &[],
            protected: &[],
            startup: &[],
            filled_deletion: false,
        };
        assert_eq!(
            folders.place(Path::new("/mnt/usb/Jarvis/models/a.gguf"), false),
            inside(MODELS)
        );
        assert_eq!(
            folders.place(Path::new("/MNT/USB/Jarvis/Models/a.gguf"), false),
            inside(MODELS)
        );
        assert_eq!(
            folders.place(Path::new("/mnt/usb/Jarvis/models"), true),
            inside(MODELS)
        );
        assert_eq!(
            folders.place(Path::new("/mnt/usb/Jarvis"), true),
            holds(MODELS)
        );
        assert_eq!(
            folders.place(Path::new("/mnt/usb/Jarvis"), false),
            Place::Elsewhere
        );
    }
}
