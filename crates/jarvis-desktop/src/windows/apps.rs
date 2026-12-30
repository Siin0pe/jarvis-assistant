//! Windows: the applications of the Start menu, by their shortcut, the user's
//! and every user's, then those of the Microsoft Store, which have none.

use std::io;
use std::path::Path;

use known_folders::{KnownFolder, get_known_folder_path};

use super::store;
use super::window::let_the_next_one_in_front;
use crate::apps::{APPS_MAX, App};
use crate::contract::AppCatalogue;
use crate::error::DesktopError;

/// Folders of the Start menu gone down at most: its groups are one or two
/// levels deep.
const DEPTH_MAX: usize = 4;

/// The system's applications.
pub(crate) struct SystemApps;

impl AppCatalogue for SystemApps {
    fn apps(&self) -> Result<Vec<App>, DesktopError> {
        let mut apps = Vec::new();
        for folder in [KnownFolder::Programs, KnownFolder::CommonPrograms]
            .into_iter()
            .filter_map(get_known_folder_path)
        {
            gather(&folder, 0, &mut apps);
        }
        // After the shortcuts, which win over a Store application of the same
        // name.
        match store::apps() {
            Ok(packaged) => apps.extend(packaged),
            // A Windows without the Store still has its shortcuts.
            Err(error) => note(&error),
        }
        apps.truncate(APPS_MAX);
        if apps.is_empty() {
            return Err(DesktopError::Unavailable(
                "the Start menu's list of applications",
            ));
        }
        Ok(apps)
    }

    fn open(&self, app: &App) -> io::Result<()> {
        let_the_next_one_in_front();
        store::id_of(&app.shortcut).map_or_else(
            || open::that_detached(&app.shortcut),
            |id| store::start(id).map_err(io::Error::other),
        )
    }
}

/// Says on stderr, which the plugin host logs, why the Store's applications
/// are missing.
#[expect(
    clippy::print_stderr,
    reason = "a plugin's server on stdio has only its error output to say what the system refused"
)]
fn note(error: &DesktopError) {
    eprintln!("jarvis-desktop: the Store's applications are not listed: {error}");
}

/// The `.lnk` shortcuts under `folder`, no link followed.
fn gather(folder: &Path, depth: usize, apps: &mut Vec<App>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        if apps.len() >= APPS_MAX {
            return;
        }
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if kind.is_dir() && depth < DEPTH_MAX {
            gather(&path, depth + 1, apps);
            continue;
        }
        let is_shortcut = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("lnk"));
        let Some(name) = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
        else {
            continue;
        };
        if kind.is_file() && is_shortcut {
            apps.push(App {
                name,
                shortcut: path,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::gather;

    #[test]
    fn every_shortcut_is_listed_an_uninstaller_included() {
        let menu = tempfile::tempdir().expect("a folder");
        for file in ["Notes.lnk", "Uninstall Notes.LNK", "readme.txt"] {
            std::fs::write(menu.path().join(file), "").expect("written");
        }
        let mut apps = Vec::new();
        gather(menu.path(), 0, &mut apps);
        let mut names: Vec<_> = apps.into_iter().map(|app| app.name).collect();
        names.sort();
        assert_eq!(names, ["Notes", "Uninstall Notes"]);
    }
}
