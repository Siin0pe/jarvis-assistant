//! A path as a model writes it, turned into the path it means before the
//! gate checks it: a usual folder named in French or in English (« bureau »,
//! `downloads`), `~`, quotes around it, and a name whose case is wrong. The
//! gate checks and the tool gets the result, never the text, so this widens
//! nothing (ADR-0007).

use std::fs;
use std::path::{Component, Path, PathBuf};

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
    /// leading French or English article (« mon », « ma », « mes », « le »,
    /// « la », « les », « my », « the »).
    fn named(&self, name: &str) -> Option<&Path> {
        let lowered = fold(name);
        let bare = strip_article(&lowered);
        let folder = match bare {
            "~" | "home" | "home folder" | "dossier personnel" | "personnel" => &self.home,
            "bureau" | "desktop" => &self.desktop,
            "documents" | "document" => &self.documents,
            "telechargements" | "telechargement" | "downloads" | "download" => &self.downloads,
            "images" | "image" | "photos" | "pictures" => &self.pictures,
            "musique" | "musiques" | "music" => &self.music,
            "videos" | "video" => &self.videos,
            _ => return None,
        };
        folder.as_deref()
    }
}

/// Leading French and English articles stripped before matching a usual
/// folder or USB key name.
const LEADING_ARTICLES: [&str; 8] = ["mon ", "ma ", "mes ", "le ", "la ", "les ", "my ", "the "];

/// `name` with one leading article from [`LEADING_ARTICLES`] stripped if
/// present.
fn strip_article(name: &str) -> &str {
    LEADING_ARTICLES
        .iter()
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
    if !matches!(
        bare,
        "cle usb" | "cle" | "usb" | "cles usb" | "usb key" | "usb drive" | "usb stick"
    ) {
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

/// `path` with each name that does not exist replaced by the one name of
/// its folder that differs only by case, where there is exactly one: a
/// case-sensitive system finds `~/documents/Notes.txt` as `~/Documents/notes.txt`.
/// A name with no such match, and everything after it, is kept as given.
pub(crate) fn matched_case(path: PathBuf) -> PathBuf {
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
        if let Some(found) = only_case_match(&matched, &name.to_string_lossy()) {
            matched.push(found);
        } else {
            matched.push(name);
            break;
        }
    }
    matched.extend(parts);
    matched
}

/// The one entry of `folder` whose name is `name` but for its case.
fn only_case_match(folder: &Path, name: &str) -> Option<std::ffi::OsString> {
    let wanted = name.to_lowercase();
    let mut matches = fs::read_dir(folder)
        .ok()?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name())
        .filter(|entry| entry.to_string_lossy().to_lowercase() == wanted);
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
        let found = matched_case(dir.join("notes").join("plan.txt"));
        assert!(found.is_file(), "{found:?}");
        let to_create = matched_case(dir.join("NOTES").join("new").join("a.txt"));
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
            matched_case(dir.join("missing").join("x")),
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
}
