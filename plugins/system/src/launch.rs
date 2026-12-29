//! What opens: an application chosen among those the system's menu
//! shows, or one already open, whose window is brought to the front; or a
//! folder the gate checked. Nothing the model writes is run: an
//! application's name only picks one of those the system lists or shows, and
//! a folder is opened only when it is a folder.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use jarvis_desktop::{
    App, DesktopError, RaiseOutcome, Window, applications, open_application, open_windows,
    raise_window,
};
use jarvis_spoken::spoken;

use crate::error::SystemError;
use crate::names::{NEAR_MAX, near};
use crate::taskbar::window_of;

/// Entries of a folder read at most for the names heard the same as a
/// missing one, proposed: as many as `files.list` reads (ADR-0063).
const ENTRIES_MAX: usize = 1_000;

/// Opens the application named `name`, case ignored: the one of that name,
/// else the only one heard the same (« bloc notes » for `Bloc-notes`), else
/// the shortest whose name starts with it, else the shortest that holds it.
/// An application already open has its window brought to the front instead,
/// one the menu does not list included. It is never opened a second time
/// because the system kept that window behind: the answer says so (JAR-648).
///
/// # Errors
///
/// No application has a name close to it, several are heard the same, this
/// system lists none, or the system refuses to open it.
pub fn open_app(name: &str) -> Result<String, SystemError> {
    // A system that cannot list its windows opens the application, as it
    // does when none is open.
    open_or_raise(
        name,
        applications(),
        || open_windows().unwrap_or_default(),
        raise_window,
        open_application,
    )
}

/// How many times the windows are read, proposed: once, and once more when the
/// one found was closed meanwhile, as another of the same application may be
/// open (a splash screen, then the main window).
const READS_MAX: usize = 2;

/// [`open_app`] among the `listed` applications and the open `windows`,
/// through `raise` and `open`.
fn open_or_raise(
    name: &str,
    listed: Result<Vec<App>, DesktopError>,
    windows: impl Fn() -> Vec<Window>,
    raise: impl Fn(&Window) -> Result<RaiseOutcome, DesktopError>,
    open: impl Fn(&App) -> Result<(), DesktopError>,
) -> Result<String, SystemError> {
    let (apps, unlisted) = match listed {
        Ok(apps) => (apps, None),
        Err(error) => (Vec::new(), Some(error)),
    };
    let chosen = choose(&apps, name);
    let menu = chosen.as_ref().ok().copied();
    // Never the window's own name: a program writes it as it likes, and this
    // answer is not marked as text from outside.
    let shown = menu.map_or(name, |app| &app.name);
    for _read in 0..READS_MAX {
        let windows = windows();
        let Some(window) = window_of(&windows, &apps, menu, name) else {
            break;
        };
        match raise(window)? {
            RaiseOutcome::InFront => {
                return Ok(format!(
                    "{shown} was already open: its window is now in front."
                ));
            }
            RaiseOutcome::Behind => {
                return Ok(format!(
                    "{shown} was already open, so it was not opened again. Its window did \
                     not come to the front: the user can click it in the taskbar."
                ));
            }
            RaiseOutcome::Gone => {}
        }
    }
    if let Some(error) = unlisted {
        return Err(error.into());
    }
    let app = chosen?;
    open(app)?;
    Ok(format!("{} is opening.", app.name))
}

/// The application `name` means among `apps`.
fn choose<'a>(apps: &'a [App], name: &str) -> Result<&'a App, SystemError> {
    let exact = name.trim().to_lowercase();
    let wanted = spoken(name);
    let no_app = |near| SystemError::NoApp {
        name: name.to_owned(),
        near,
    };
    if wanted.is_empty() {
        return Err(no_app(Vec::new()));
    }
    if let Some(app) = apps.iter().find(|app| app.name.to_lowercase() == exact) {
        return Ok(app);
    }
    let alike: Vec<&App> = apps
        .iter()
        .filter(|app| spoken(&app.name) == wanted)
        .collect();
    match alike.as_slice() {
        [] => {}
        [app] => return Ok(*app),
        several => {
            let names = several.iter().take(NEAR_MAX);
            return Err(no_app(names.map(|app| app.name.clone()).collect()));
        }
    }
    let shortest = |matches: &dyn Fn(&str) -> bool| {
        apps.iter()
            .filter(|app| matches(&app.name.to_lowercase()))
            .min_by_key(|app| (app.name.len(), app.name.clone()))
    };
    // A part of a name is matched as written: heard the same and partial at
    // once would open an application nobody named.
    let found = shortest(&|candidate| candidate.starts_with(&exact))
        .or_else(|| shortest(&|candidate| candidate.contains(&exact)));
    found.ok_or_else(|| no_app(near(apps.iter().map(|app| app.name.as_str()), &wanted)))
}

/// The folders of the nearest existing folder above `path` whose name is
/// heard the same as the first missing one, sorted, at most [`NEAR_MAX`].
/// Never opened in its place: the gate did not check them. Only names the
/// model already wrote, but for case, accents and separators, so no text
/// from outside reaches it here.
fn heard_the_same(path: &Path) -> Vec<String> {
    let missing = path
        .ancestors()
        .zip(path.ancestors().skip(1))
        .find(|(_, folder)| fs::symlink_metadata(folder).is_ok_and(|found| found.is_dir()));
    let Some((wanted, folder)) = missing else {
        return Vec::new();
    };
    let Some(name) = wanted.file_name() else {
        return Vec::new();
    };
    let name = spoken(&name.to_string_lossy());
    if name.is_empty() {
        return Vec::new();
    }
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut near: Vec<String> = entries
        .take(ENTRIES_MAX)
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter(|entry| spoken(&entry.file_name().to_string_lossy()) == name)
        .map(|entry| entry.path().display().to_string())
        .collect();
    near.sort();
    near.truncate(NEAR_MAX);
    near
}

/// Opens the folder at `path` in the system's file manager.
///
/// # Errors
///
/// The path is not absolute, is not a folder (a file, a link, or nothing:
/// the folders heard the same are then named), or the system refuses to
/// open it.
pub fn open_folder(path: &str) -> Result<String, SystemError> {
    let folder = Path::new(path);
    if !folder.is_absolute() {
        return Err(SystemError::NotAbsolute(path.to_owned()));
    }
    // A file would be run by its handler: only a folder is opened.
    let found = fs::symlink_metadata(folder);
    if !found.as_ref().is_ok_and(fs::Metadata::is_dir) {
        let near = match found {
            Err(err) if err.kind() == ErrorKind::NotFound => heard_the_same(folder),
            Ok(_) | Err(_) => Vec::new(),
        };
        return Err(SystemError::NotAFolder {
            path: folder.to_owned(),
            near,
        });
    }
    jarvis_desktop::open_folder(folder)?;
    Ok(format!("{} is open.", folder.display()))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::PathBuf;

    use jarvis_desktop::{AppName, Place};

    use super::{App, RaiseOutcome, SystemError, Window, choose, fs, open_folder, open_or_raise};

    fn apps(names: &[&str]) -> Vec<App> {
        names
            .iter()
            .map(|name| App {
                name: (*name).to_owned(),
                shortcut: PathBuf::from(format!("{name}.lnk")),
            })
            .collect()
    }

    #[test]
    fn an_open_application_is_opened_again_only_when_its_window_is_gone() {
        let window = |app: &str| Window {
            id: 1,
            app: AppName::Program(app.to_owned()),
            described: None,
            program: app.to_owned(),
            title: "A title".to_owned(),
            place: Place::Minimized,
            pinned: false,
        };
        // What is said, then what was done.
        let asked = |name: &str, menu: &[&str], outcome: RaiseOutcome| {
            let done = RefCell::new(Vec::new());
            // Read last first: closed once its window is gone.
            let windows = RefCell::new(vec![vec![window("Music Player")]]);
            let said = open_or_raise(
                name,
                Ok(apps(menu)),
                || windows.borrow_mut().pop().unwrap_or_default(),
                |window| {
                    done.borrow_mut().push(format!("raise {}", window.program));
                    Ok(outcome)
                },
                |app| {
                    done.borrow_mut().push(format!("open {}", app.name));
                    Ok(())
                },
            );
            (said.ok(), done.into_inner())
        };
        let front = |name: &str| {
            let said = format!("{name} was already open: its window is now in front.");
            (Some(said), vec!["raise Music Player".to_owned()])
        };
        assert_eq!(
            asked("music", &["Music"], RaiseOutcome::InFront),
            front("Music")
        );
        // In no menu: said as it was asked, never as its window says.
        assert_eq!(asked("music", &[], RaiseOutcome::InFront), front("music"));
        let (said, done) = asked("music", &["Music"], RaiseOutcome::Behind);
        assert_eq!(done, ["raise Music Player"]);
        let said = said.expect("said");
        assert!(said.starts_with("Music was already open"), "{said}");
        assert!(said.contains("not opened again"), "{said}");
        assert!(said.contains("did not come to the front"), "{said}");
        assert_eq!(
            asked("music", &["Music"], RaiseOutcome::Gone),
            (
                Some("Music is opening.".to_owned()),
                vec!["raise Music Player".to_owned(), "open Music".to_owned()]
            )
        );
        assert_eq!(
            asked("word", &["Word"], RaiseOutcome::InFront).1,
            ["open Word"]
        );
    }

    #[test]
    fn another_window_of_the_application_is_raised_when_the_first_one_is_gone() {
        let window = |id| Window {
            id,
            app: AppName::Program("Music".to_owned()),
            described: None,
            program: "music".to_owned(),
            title: "A title".to_owned(),
            place: Place::Minimized,
            pinned: false,
        };
        let reads = RefCell::new(vec![vec![window(2)], vec![window(1), window(2)]]);
        let said = open_or_raise(
            "music",
            Ok(apps(&["Music"])),
            || reads.borrow_mut().pop().unwrap_or_default(),
            |window| {
                Ok(if window.id == 1 {
                    RaiseOutcome::Gone
                } else {
                    RaiseOutcome::InFront
                })
            },
            |app| panic!("{} was opened a second time", app.name),
        );
        assert!(said.expect("said").contains("now in front"));
    }

    #[test]
    fn an_application_is_its_name_then_the_shortest_that_starts_or_holds_it() {
        let listed = apps(&[
            "Word",
            "WordPad",
            "Google Chrome",
            "Chrome Remote Desktop",
            "Bloc-notes",
        ]);
        let chosen = |name: &str| choose(&listed, name).map(|app| app.name.as_str()).ok();
        assert_eq!(chosen("word"), Some("Word"));
        assert_eq!(chosen("WORDP"), Some("WordPad"));
        assert_eq!(chosen("chrome"), Some("Chrome Remote Desktop"));
        assert_eq!(chosen(" google "), Some("Google Chrome"));
        assert_eq!(chosen("bloc"), Some("Bloc-notes"));
        assert_eq!(chosen(""), None);
    }

    #[test]
    fn an_application_heard_the_same_is_chosen_only_when_it_is_the_only_one() {
        let listed = apps(&["Bloc-notes", "Éditeur_photo", "A-B", "A_B", "A B C"]);
        let chosen = |name: &str| choose(&listed, name).map(|app| app.name.as_str()).ok();
        assert_eq!(chosen("bloc notes"), Some("Bloc-notes"));
        assert_eq!(chosen("editeur photo"), Some("Éditeur_photo"));
        // The exact name wins over the one heard the same.
        assert_eq!(chosen("a_b"), Some("A_B"));
        assert_eq!(chosen("-"), None);
        let Err(SystemError::NoApp { near, .. }) = choose(&listed, "a b") else {
            panic!("one of the two was chosen");
        };
        assert_eq!(near, ["A-B", "A_B"]);
        // Only a part of a name heard the same: offered, never chosen.
        let listed = apps(&["Bloc-notes Pro", "Bloc_notes Entreprise"]);
        let Err(SystemError::NoApp { near, .. }) = choose(&listed, "bloc notes") else {
            panic!("an application nobody named was chosen");
        };
        assert_eq!(near, ["Bloc-notes Pro", "Bloc_notes Entreprise"]);
    }

    #[test]
    fn a_dictated_folder_is_named_and_never_opened_in_its_place() {
        let dir = tempfile::tempdir().expect("a folder");
        for folder in ["jarvis-assistant", "jarvis"] {
            fs::create_dir(dir.path().join(folder)).expect("created");
        }
        // A file heard the same is not a folder to open.
        fs::write(dir.path().join("jarvis_assistant"), "").expect("written");
        let real = dir.path().join("jarvis-assistant").display().to_string();
        let dictated = dir.path().join("Jarvis assistant");
        for path in [dictated.clone(), dictated.join("docs")] {
            let Err(SystemError::NotAFolder { near, .. }) = open_folder(&path.to_string_lossy())
            else {
                panic!("{} was opened", path.display());
            };
            assert_eq!(near, [real.as_str()]);
        }
    }

    #[test]
    fn a_separator_only_folder_name_offers_nothing() {
        let dir = tempfile::tempdir().expect("a folder");
        fs::create_dir(dir.path().join("_")).expect("created");
        let Err(SystemError::NotAFolder { near, .. }) =
            open_folder(&dir.path().join("-").to_string_lossy())
        else {
            panic!("a missing separator-only folder was opened");
        };
        assert_eq!(near, Vec::<String>::new());
    }

    #[test]
    fn an_unknown_application_names_the_closest_ones() {
        let listed = apps(&["Calculatrice", "Calendrier", "Paint"]);
        let Err(SystemError::NoApp { near, .. }) = choose(&listed, "calculette") else {
            panic!("an application was chosen");
        };
        assert_eq!(near, ["Calculatrice"]);
    }

    #[test]
    fn only_a_folder_is_opened() {
        let dir = tempfile::tempdir().expect("a folder");
        let file = dir.path().join("run.bat");
        fs::write(&file, "").expect("written");
        assert!(matches!(
            open_folder(&file.to_string_lossy()),
            Err(SystemError::NotAFolder { .. })
        ));
        assert!(matches!(
            open_folder(&dir.path().join("missing").to_string_lossy()),
            Err(SystemError::NotAFolder { .. })
        ));
        assert!(matches!(
            open_folder("relative"),
            Err(SystemError::NotAbsolute(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_never_followed_for_similar_folders() {
        let outside = tempfile::tempdir().expect("a folder");
        fs::create_dir(outside.path().join("jarvis-assistant")).expect("created");
        let dir = tempfile::tempdir().expect("a folder");
        std::os::unix::fs::symlink(outside.path(), dir.path().join("door")).expect("linked");
        let through_link = dir.path().join("door").join("Jarvis assistant");
        let Err(SystemError::NotAFolder { near, .. }) =
            open_folder(&through_link.to_string_lossy())
        else {
            panic!("a folder behind a link was opened");
        };
        assert_eq!(near, Vec::<String>::new());
    }
}
