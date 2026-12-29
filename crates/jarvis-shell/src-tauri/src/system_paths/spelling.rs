//! A path as a model writes it, turned into the path it means before the
//! gate checks it: a usual folder named in French or in English (« bureau »,
//! `downloads`), `~`, quotes around it, a name whose case is wrong, and
//! (when reading or opening) a dictated folder name whose accents or
//! separators differ from the single matching directory on disk. The gate
//! checks and the tool gets the result, never the text, so this widens
//! nothing (ADR-0007, ADR-0092).

use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};

use jarvis_core::PathLookup;
use jarvis_spoken::spoken;

mod en;
mod fr;

/// The user's usual folders, as the system gives them: on Windows the
/// Known Folders API, which follows a folder moved into `OneDrive`; on Linux
/// the XDG user folders, in the user's language (`~/Bureau`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct KnownFolders {
    pub(crate) home: Option<PathBuf>,
    pub(crate) desktop: Option<PathBuf>,
    pub(crate) documents: Option<PathBuf>,
    pub(crate) downloads: Option<PathBuf>,
    pub(crate) pictures: Option<PathBuf>,
    pub(crate) music: Option<PathBuf>,
    pub(crate) videos: Option<PathBuf>,
}

impl KnownFolders {
    /// The folders of the user Jarvis runs as.
    pub(crate) fn of_this_user() -> Self {
        Self {
            home: dirs::home_dir(),
            desktop: dirs::desktop_dir(),
            documents: dirs::document_dir(),
            downloads: dirs::download_dir(),
            pictures: dirs::picture_dir(),
            music: dirs::audio_dir(),
            videos: dirs::video_dir(),
        }
    }

    /// The folder `name` means, case and accents ignored, with or without a
    /// leading article: `~`, or a name of a usual folder in any language.
    fn named(&self, name: &str) -> Option<&Path> {
        let lowered = fold(name);
        let bare = strip_article(&lowered);
        if bare == "~" {
            return self.home.as_deref();
        }
        [
            (&self.home, [fr::HOME, en::HOME]),
            (&self.desktop, [fr::DESKTOP, en::DESKTOP]),
            (&self.documents, [fr::DOCUMENTS, en::DOCUMENTS]),
            (&self.downloads, [fr::DOWNLOADS, en::DOWNLOADS]),
            (&self.pictures, [fr::PICTURES, en::PICTURES]),
            (&self.music, [fr::MUSIC, en::MUSIC]),
            (&self.videos, [fr::VIDEOS, en::VIDEOS]),
        ]
        .into_iter()
        .find(|(_, names)| names.iter().any(|language| language.contains(&bare)))
        .and_then(|(folder, _)| folder.as_deref())
    }
}

/// `name` with one leading article stripped if present.
fn strip_article(name: &str) -> &str {
    fr::ARTICLES
        .iter()
        .chain(en::ARTICLES)
        .find_map(|article| name.strip_prefix(*article))
        .unwrap_or(name)
}

/// `name` in lower case, the accents of French taken off, spaces trimmed.
fn fold(name: &str) -> String {
    name.trim()
        .chars()
        .flat_map(char::to_lowercase)
        .map(|letter| match letter {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' | 'ä' => 'a',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Whether `letter` is a quote a model may put around a path.
const fn is_quote(letter: char) -> bool {
    matches!(
        letter,
        '"' | '\'' | '`' | '«' | '»' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}'
    )
}

/// The path `text` means: quotes and spaces around it taken off, and a
/// first part that is `~` or a usual folder's name replaced by that folder
/// (`documents/notes.txt`, `~\Bureau`). Any other text is kept as it is:
/// the resolver refuses it unless it is absolute.
pub(crate) fn spelled(text: &str, known: impl FnOnce() -> KnownFolders) -> PathBuf {
    let text = text.trim().trim_matches(is_quote).trim();
    if Path::new(text).is_absolute() {
        return PathBuf::from(text);
    }
    let (head, rest) = text.split_once(['/', '\\']).unwrap_or((text, ""));
    let known = known();
    let Some(folder) = known.named(head) else {
        return PathBuf::from(text);
    };
    let mut path = folder.to_path_buf();
    path.extend(rest.split(['/', '\\']).filter(|part| !part.is_empty()));
    path
}

/// The path `text` means when its first part names a USB key (« clé USB »,
/// « ma clé », `usb`), on the one removable drive `drives` gives; `None`
/// when it names none. No key, or several, is the reason the path cannot be
/// read, for the model to tell the user or to name the drive.
pub(crate) fn usb_key(
    text: &str,
    drives: impl FnOnce() -> Vec<PathBuf>,
) -> Option<Result<PathBuf, String>> {
    let text = text.trim().trim_matches(is_quote).trim();
    let (head, rest) = text.split_once(['/', '\\']).unwrap_or((text, ""));
    let lowered = fold(head);
    let bare = strip_article(&lowered);
    if !fr::USB_KEY
        .iter()
        .chain(en::USB_KEY)
        .any(|key| *key == bare)
    {
        return None;
    }
    let drives = drives();
    let [drive] = drives.as_slice() else {
        return Some(Err(if drives.is_empty() {
            "no USB key is plugged in".to_owned()
        } else {
            let listed: Vec<String> = drives.iter().map(|d| d.display().to_string()).collect();
            format!(
                "several USB keys are plugged in ({}): ask the user which one, then use its path",
                listed.join(", ")
            )
        }));
    };
    let mut path = drive.clone();
    path.extend(rest.split(['/', '\\']).filter(|part| !part.is_empty()));
    Some(Ok(path))
}

/// Result of matching one missing path segment against a folder's entries.
enum NameMatch {
    /// No entry matched.
    None,
    /// Exactly one entry matched.
    One(OsString),
    /// Two or more entries matched: ambiguous, so nothing is chosen.
    Ambiguous,
}

/// `path` with each name that does not exist replaced by the one name of
/// its folder that matches it: exact on disk first, then differing only by
/// case, then (under [`PathLookup::SpokenFolders`]) the one directory heard
/// the same (case, accents, spaces, hyphens and underscores ignored).
/// A name with no unique match, and everything after it, is kept as given.
pub(crate) fn matched_name(path: PathBuf, lookup: PathLookup) -> PathBuf {
    if fs::symlink_metadata(&path).is_ok() {
        return path;
    }
    let mut matched = PathBuf::new();
    let mut parts = path.components();
    for part in parts.by_ref() {
        let Component::Normal(name) = part else {
            matched.push(part);
            continue;
        };
        let given = matched.join(name);
        if fs::symlink_metadata(&given).is_ok() {
            matched = given;
            continue;
        }
        let name_text = name.to_string_lossy();
        let found = match only_case_match(&matched, &name_text) {
            NameMatch::One(found) => Some(found),
            NameMatch::Ambiguous => None,
            NameMatch::None => match lookup {
                PathLookup::Exact => None,
                PathLookup::SpokenFolders => only_spoken_folder_match(&matched, &name_text),
            },
        };
        if let Some(found) = found {
            matched.push(found);
        } else {
            matched.push(name);
            break;
        }
    }
    matched.extend(parts);
    matched
}

/// The entry of `folder` whose name is `name` but for its case.
fn only_case_match(folder: &Path, name: &str) -> NameMatch {
    let wanted = name.to_lowercase();
    let Ok(entries) = fs::read_dir(folder) else {
        return NameMatch::None;
    };
    let mut matches = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .filter(|entry| entry.to_string_lossy().to_lowercase() == wanted);
    let Some(first) = matches.next() else {
        return NameMatch::None;
    };
    if matches.next().is_some() {
        NameMatch::Ambiguous
    } else {
        NameMatch::One(first)
    }
}

/// The one directory (or link to a directory) of `folder` whose name is
/// heard the same as `name` (`jarvis_spoken::spoken`). A link is allowed so
/// `soft_canonicalize` follows it and the gate checks its real target.
fn only_spoken_folder_match(folder: &Path, name: &str) -> Option<OsString> {
    let wanted = spoken(name);
    if wanted.is_empty() {
        return None;
    }
    let mut matches = fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| spoken(&entry.file_name().to_string_lossy()) == wanted)
        .filter(|entry| fs::metadata(entry.path()).is_ok_and(|meta| meta.is_dir()))
        .map(|entry| entry.file_name());
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(root: &Path) -> KnownFolders {
        KnownFolders {
            home: Some(root.to_path_buf()),
            desktop: Some(root.join("OneDrive").join("Bureau")),
            documents: Some(root.join("Documents")),
            downloads: Some(root.join("Downloads")),
            pictures: Some(root.join("Pictures")),
            music: Some(root.join("Music")),
            videos: Some(root.join("Videos")),
        }
    }

    #[test]
    fn a_usual_folder_is_named_in_french_or_in_english() {
        let root = std::env::temp_dir();
        let folders = known(&root);
        for (text, folder) in [
            ("bureau", &folders.desktop),
            ("Desktop", &folders.desktop),
            ("mon bureau", &folders.desktop),
            ("Téléchargements", &folders.downloads),
            ("downloads", &folders.downloads),
            ("mes documents", &folders.documents),
            ("images", &folders.pictures),
            ("musique", &folders.music),
            ("la musique", &folders.music),
            ("vidéos", &folders.videos),
            ("la vidéo", &folders.videos),
            ("dossier personnel", &folders.home),
            ("~", &folders.home),
            ("« bureau »", &folders.desktop),
            ("\"Documents\"", &folders.documents),
        ] {
            assert_eq!(
                Some(spelled(text, || folders.clone())),
                folder.clone(),
                "{text}"
            );
        }
    }

    #[test]
    fn a_path_may_start_with_a_usual_folder_or_a_tilde() {
        let root = std::env::temp_dir();
        let folders = known(&root);
        assert_eq!(
            spelled("documents/notes/a.txt", || folders.clone()),
            root.join("Documents").join("notes").join("a.txt")
        );
        assert_eq!(
            spelled("la musique/liste.txt", || folders.clone()),
            root.join("Music").join("liste.txt")
        );
        assert_eq!(
            spelled("~\\Music\\", || folders.clone()),
            root.join("Music")
        );
    }

    #[test]
    fn any_other_text_is_kept_and_an_absolute_path_reads_no_folder() {
        let root = std::env::temp_dir();
        assert_eq!(
            spelled("notes.txt", || known(&root)),
            PathBuf::from("notes.txt")
        );
        let absolute = root.join("bureau").to_string_lossy().into_owned();
        let quoted = format!("'{absolute}'");
        assert_eq!(
            spelled(&quoted, || panic!("an absolute path reads no folder")),
            PathBuf::from(&absolute)
        );
    }

    #[test]
    fn a_name_whose_case_is_wrong_is_found_when_it_is_the_only_one() {
        let temp = tempfile::tempdir().unwrap();
        let dir = soft_canonicalize::soft_canonicalize(temp.path()).unwrap();
        std::fs::create_dir(dir.join("Notes")).unwrap();
        std::fs::write(dir.join("Notes").join("Plan.txt"), "").unwrap();
        // A case-insensitive system finds the given spelling as it is.
        let found = matched_name(dir.join("notes").join("plan.txt"), PathLookup::Exact);
        assert!(found.is_file(), "{found:?}");
        let to_create = matched_name(
            dir.join("NOTES").join("new").join("a.txt"),
            PathLookup::Exact,
        );
        assert!(
            to_create.ends_with(Path::new("new").join("a.txt")),
            "{to_create:?}"
        );
        assert!(
            to_create.parent().unwrap().parent().unwrap().is_dir(),
            "{to_create:?}"
        );
        #[cfg(unix)]
        assert_eq!(found, dir.join("Notes").join("Plan.txt"));
        #[cfg(unix)]
        assert_eq!(to_create, dir.join("Notes").join("new").join("a.txt"));
        assert_eq!(
            matched_name(dir.join("missing").join("x"), PathLookup::Exact),
            dir.join("missing").join("x")
        );
    }

    #[test]
    fn a_usb_key_is_the_one_removable_drive_or_a_reason() {
        let key = PathBuf::from("E:").join("");
        let one = || vec![key.clone()];
        assert_eq!(usb_key("ma clé USB", one), Some(Ok(key.clone())));
        assert_eq!(
            usb_key("clé usb/cours/fiche.docx", one),
            Some(Ok(key.join("cours").join("fiche.docx")))
        );
        assert_eq!(usb_key("« USB »", one), Some(Ok(key.clone())));
        let none = usb_key("clé USB", Vec::new);
        assert_eq!(none, Some(Err("no USB key is plugged in".to_owned())));
        let several = usb_key("clé USB", || vec![key.clone(), PathBuf::from("F:")]);
        assert!(
            matches!(&several, Some(Err(reason)) if reason.contains("several") && reason.contains("F:")),
            "{several:?}"
        );
        // Any other name reads no drive.
        assert_eq!(
            usb_key("documents/clé usb.txt", || panic!("no drive is read")),
            None
        );
    }

    #[test]
    fn a_dictated_folder_resolves_only_under_spoken_folders_and_when_unique() {
        let temp = tempfile::tempdir().unwrap();
        let dir = soft_canonicalize::soft_canonicalize(temp.path()).unwrap();
        for folder in [
            "jarvis-assistant",
            "jarvis-assistant/sous-dossier",
            "Été_2026",
            "E\u{301}tude-1",
            "Œuvres-complètes",
            "mes-notes",
            "mes_notes",
            "_",
        ] {
            std::fs::create_dir_all(dir.join(folder)).unwrap();
        }
        std::fs::write(
            dir.join("jarvis-assistant")
                .join("sous-dossier")
                .join("plan.txt"),
            "",
        )
        .unwrap();
        // A regular file heard the same does not resolve and does not hide a folder.
        std::fs::write(dir.join("jarvis_assistant"), "").unwrap();
        std::fs::write(dir.join("compte-rendu.txt"), "").unwrap();

        for (dictated, real) in [
            ("Jarvis assistant", "jarvis-assistant"),
            ("ete 2026", "Été_2026"),
            ("ete-2026", "Été_2026"),
            ("étude 1", "E\u{301}tude-1"),
            ("etude_1", "E\u{301}tude-1"),
            ("oeuvres completes", "Œuvres-complètes"),
        ] {
            assert_eq!(
                matched_name(dir.join(dictated), PathLookup::SpokenFolders),
                dir.join(real),
                "{dictated}"
            );
            assert_eq!(
                matched_name(dir.join(dictated), PathLookup::Exact),
                dir.join(dictated),
                "exact must not resolve {dictated}"
            );
        }

        // Nested dictated folders resolve down to the file inside.
        assert_eq!(
            matched_name(
                dir.join("Jarvis assistant")
                    .join("sous dossier")
                    .join("plan.txt"),
                PathLookup::SpokenFolders
            ),
            dir.join("jarvis-assistant")
                .join("sous-dossier")
                .join("plan.txt")
        );

        // Exact files, missing files, ambiguous folders and separator-only names stay as given.
        for unchanged in ["jarvis_assistant", "compte rendu.txt", "mes notes", "-"] {
            assert_eq!(
                matched_name(dir.join(unchanged), PathLookup::SpokenFolders),
                dir.join(unchanged),
                "{unchanged}"
            );
        }
    }

    #[test]
    fn exact_and_case_matches_win_over_a_spoken_folder_match() {
        let temp = tempfile::tempdir().unwrap();
        let dir = soft_canonicalize::soft_canonicalize(temp.path()).unwrap();
        std::fs::create_dir(dir.join("jarvis-assistant")).unwrap();
        std::fs::create_dir(dir.join("Jarvis assistant")).unwrap();

        assert_eq!(
            matched_name(dir.join("Jarvis assistant"), PathLookup::SpokenFolders),
            dir.join("Jarvis assistant")
        );

        #[cfg(unix)]
        {
            // Case-only match beats spoken match when both exist.
            assert_eq!(
                matched_name(dir.join("JARVIS ASSISTANT"), PathLookup::SpokenFolders),
                dir.join("Jarvis assistant")
            );
            // Case ambiguity between a folder and a file resolves nothing.
            std::fs::create_dir(dir.join("Notes")).unwrap();
            std::fs::write(dir.join("notes"), "").unwrap();
            assert_eq!(
                matched_name(dir.join("NOTES"), PathLookup::SpokenFolders),
                dir.join("NOTES")
            );
        }
    }
}
