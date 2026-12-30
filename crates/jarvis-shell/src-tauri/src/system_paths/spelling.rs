//! A missing folder segment heard the same as a directory on disk
//! (`jarvis-spoken`) under `PathLookup::SpokenFolders`. The gate checks and
//! the tool gets the result, never the text, so this widens nothing
//! (ADR-0007, ADR-0092).

use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};

use jarvis_core::PathLookup;
use jarvis_spoken::spoken;

/// `path` with each missing folder segment replaced by the one directory
/// heard the same under [`PathLookup::SpokenFolders`] (case, accents, spaces,
/// hyphens and underscores ignored). A name with no unique match, and
/// everything after it, is kept as given; under [`PathLookup::Exact`] the
/// path is kept as given.
pub(crate) fn matched_name(path: PathBuf, lookup: PathLookup) -> PathBuf {
    if lookup == PathLookup::Exact || fs::symlink_metadata(&path).is_ok() {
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
        if let Some(found) = only_spoken_folder_match(&matched, &name_text) {
            matched.push(found);
        } else {
            matched.push(name);
            break;
        }
    }
    matched.extend(parts);
    matched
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
    fn exact_names_win_and_an_ambiguous_spoken_name_resolves_nothing() {
        let temp = tempfile::tempdir().unwrap();
        let dir = soft_canonicalize::soft_canonicalize(temp.path()).unwrap();
        std::fs::create_dir(dir.join("jarvis-assistant")).unwrap();
        std::fs::create_dir(dir.join("Jarvis assistant")).unwrap();
        std::fs::create_dir(dir.join("Notes")).unwrap();
        std::fs::write(dir.join("notés"), "").unwrap();

        assert_eq!(
            matched_name(dir.join("Jarvis assistant"), PathLookup::SpokenFolders),
            dir.join("Jarvis assistant")
        );
        // Two directories heard the same: nothing is chosen.
        assert_eq!(
            matched_name(dir.join("JARVIS ASSISTANT"), PathLookup::SpokenFolders),
            dir.join("JARVIS ASSISTANT")
        );
        // A regular file heard the same does not hide a directory.
        assert_eq!(
            matched_name(dir.join("Nôtés"), PathLookup::SpokenFolders),
            dir.join("Notes")
        );
        // A name in the wrong case is kept as written.
        assert_eq!(
            matched_name(dir.join("NOTES"), PathLookup::Exact),
            dir.join("NOTES")
        );
    }
}
