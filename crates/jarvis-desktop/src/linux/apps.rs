//! Linux: the `.desktop` files of the desktop's menu, and `gio` to launch
//! them.

use std::collections::HashSet;
use std::io;
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use freedesktop_desktop_entry::{
    DesktopEntry, Iter, current_desktop, default_paths, get_languages_from_env,
};

use crate::apps::{APPS_MAX, App};
use crate::contract::AppCatalogue;
use crate::error::DesktopError;

/// `GLib`'s launcher: it runs an application as the desktop's menu does, in a
/// terminal or over D-Bus when its file asks for it. `xdg-open` may
/// show the file instead of launching it.
const LAUNCHER: &str = "gio";

/// The system's applications.
pub(crate) struct SystemApps;

impl AppCatalogue for SystemApps {
    fn apps(&self) -> Result<Vec<App>, DesktopError> {
        const WHAT: &str = "the list of applications";
        // `default_paths` panics without a home folder.
        if std::env::home_dir().is_none() {
            return Err(DesktopError::Unavailable(WHAT));
        }
        let menu = Menu {
            languages: get_languages_from_env(),
            desktops: current_desktop().unwrap_or_default(),
        };
        let apps = menu.apps(default_paths());
        if apps.is_empty() {
            return Err(DesktopError::Unavailable(WHAT));
        }
        Ok(apps)
    }

    fn open(&self, app: &App) -> io::Result<()> {
        // Its own process group: Jarvis kills the plugin's when it ends, and
        // the application must live on. `gio` returns once it has launched.
        let status = Command::new(LAUNCHER)
            .arg("launch")
            .arg(&app.shortcut)
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| io::Error::new(error.kind(), format!("{LAUNCHER}: {error}")))?;
        if status.success() {
            Ok(())
        } else {
            Err(io::Error::other(format!("{LAUNCHER} launch: {status}")))
        }
    }
}

/// The menu of the user's desktop.
struct Menu {
    /// The user's languages, the preferred one first.
    languages: Vec<String>,
    /// The names of the desktop that runs.
    desktops: Vec<String>,
}

impl Menu {
    /// The applications of `folders`, the first folder winning over the next
    /// ones for a file of the same name, as the menu does: a user's file
    /// replaces or hides the system's.
    fn apps(&self, folders: impl Iterator<Item = PathBuf>) -> Vec<App> {
        let mut seen = HashSet::new();
        Iter::new(folders)
            .take(APPS_MAX)
            .filter_map(|path| DesktopEntry::from_path(path, Some(&self.languages)).ok())
            .filter(|entry| seen.insert(entry.id().to_owned()))
            .filter(|entry| self.shows(entry))
            .filter_map(|entry| {
                let name = entry.name(&self.languages)?.into_owned();
                Some(App {
                    name,
                    shortcut: entry.path,
                })
            })
            .collect()
    }

    fn shows(&self, entry: &DesktopEntry) -> bool {
        let names_this = |desktops: Vec<&str>| {
            desktops.iter().any(|name| {
                self.desktops
                    .iter()
                    .any(|here| here.eq_ignore_ascii_case(name))
            })
        };
        entry.type_() == Some("Application")
            && !entry.hidden()
            && !entry.no_display()
            && entry.only_show_in().is_none_or(names_this)
            && !entry.not_show_in().is_some_and(names_this)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    fn write(folder: &Path, file: &str, lines: &str) {
        fs::create_dir_all(folder).expect("created");
        let text = format!("[Desktop Entry]\nExec=true\n{lines}\n");
        fs::write(folder.join(file), text).expect("written");
    }

    #[test]
    fn the_menu_shows_what_the_desktop_shows_in_the_user_s_language() {
        let dir = tempfile::tempdir().expect("a folder");
        let (user, system) = (dir.path().join("user"), dir.path().join("system"));
        let app = |lines: &str| format!("Type=Application\n{lines}");
        write(
            &system,
            "calc.desktop",
            &app("Name=Calculator\nName[fr]=Calculatrice"),
        );
        write(
            &system,
            "handler.desktop",
            &app("Name=Handler\nNoDisplay=true"),
        );
        write(&system, "site.desktop", "Type=Link\nName=Site");
        write(
            &system,
            "kde.desktop",
            &app("Name=Kde only\nOnlyShowIn=KDE;"),
        );
        write(
            &system,
            "gnome.desktop",
            &app("Name=Gnome only\nOnlyShowIn=GNOME;"),
        );
        write(
            &system,
            "not.desktop",
            &app("Name=Not here\nNotShowIn=GNOME;"),
        );
        write(&system, "removed.desktop", &app("Name=Removed"));
        write(&system, "mine.desktop", &app("Name=Theirs"));
        // The user's file hides the system's, or replaces it.
        write(&user, "removed.desktop", &app("Name=Removed\nHidden=true"));
        write(&user, "mine.desktop", &app("Name=Mine"));
        let menu = Menu {
            languages: vec!["fr_FR".to_owned()],
            desktops: vec!["ubuntu".to_owned(), "gnome".to_owned()],
        };
        let mut names: Vec<_> = menu
            .apps([user, system].into_iter())
            .into_iter()
            .map(|app| app.name)
            .collect();
        names.sort();
        assert_eq!(names, ["Calculatrice", "Gnome only", "Mine"]);
    }
}
