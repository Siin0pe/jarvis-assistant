//! What opens: an application chosen among the Start menu's shortcuts, or a
//! folder the gate checked. Nothing the model writes is run: an
//! application's name only picks one of the shortcuts the system lists, and
//! a folder is opened only when it is a folder.

use std::fs;
use std::path::Path;

use crate::apps::App;
use crate::error::SystemError;

// One module per system (ADR-0014): where the applications are listed.
#[cfg(windows)]
mod windows;
#[cfg(windows)]
use self::windows as system;

#[cfg(not(windows))]
mod other;
#[cfg(not(windows))]
use self::other as system;

/// Closest names given at most when no application has the name asked.
const NEAR_MAX: usize = 5;

/// Opens the application named `name`, case ignored: the one of that name,
/// else the shortest whose name starts with it, else the shortest that holds
/// it.
///
/// # Errors
///
/// No application has a name close to it, this system lists none, or the
/// system refuses to open it.
pub fn open_app(name: &str) -> Result<String, SystemError> {
    let apps = system::apps()?;
    let app = choose(&apps, name)?;
    open::that_detached(&app.shortcut).map_err(|source| SystemError::Io {
        what: format!("{} could not be opened", app.name),
        source,
    })?;
    Ok(format!("{} is opening.", app.name))
}

/// The application `name` means among `apps`.
fn choose<'a>(apps: &'a [App], name: &str) -> Result<&'a App, SystemError> {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return Err(SystemError::NoApp {
            name: name.to_owned(),
            near: Vec::new(),
        });
    }
    let shortest = |matches: &dyn Fn(&str) -> bool| {
        apps.iter()
            .filter(|app| matches(&app.name.to_lowercase()))
            .min_by_key(|app| (app.name.len(), app.name.clone()))
    };
    let found = shortest(&|candidate| candidate == wanted)
        .or_else(|| shortest(&|candidate| candidate.starts_with(&wanted)))
        .or_else(|| shortest(&|candidate| candidate.contains(&wanted)));
    found.ok_or_else(|| SystemError::NoApp {
        name: name.to_owned(),
        near: near(apps, &wanted),
    })
}

/// Letters two words must start with alike to be close.
const SHARED_START: usize = 4;

/// The names of `apps` with a word that starts like a word of `wanted`
/// (its first [`SHARED_START`] letters), at most [`NEAR_MAX`], sorted.
fn near(apps: &[App], wanted: &str) -> Vec<String> {
    let words: Vec<&str> = wanted
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| word.chars().count() >= SHARED_START)
        .collect();
    let mut names: Vec<String> = apps
        .iter()
        .filter(|app| {
            let candidate = app.name.to_lowercase();
            words.iter().any(|word| {
                candidate
                    .split(|letter: char| !letter.is_alphanumeric())
                    .any(|part| shared_start(part, word) >= SHARED_START)
            })
        })
        .map(|app| app.name.clone())
        .collect();
    names.sort();
    names.dedup();
    names.truncate(NEAR_MAX);
    names
}

/// How many letters `a` and `b` start with alike.
fn shared_start(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}

/// Opens the folder at `path` in the system's file manager.
///
/// # Errors
///
/// The path is not absolute, is not a folder (a file, a link, nothing), or
/// the system refuses to open it.
pub fn open_folder(path: &str) -> Result<String, SystemError> {
    let folder = Path::new(path);
    if !folder.is_absolute() {
        return Err(SystemError::NotAbsolute(path.to_owned()));
    }
    // A file would be run by its handler: only a folder is opened.
    let is_folder = fs::symlink_metadata(folder).is_ok_and(|found| found.is_dir());
    if !is_folder {
        return Err(SystemError::NotAFolder(folder.to_owned()));
    }
    open::that_detached(folder).map_err(|source| SystemError::Io {
        what: format!("{} could not be opened", folder.display()),
        source,
    })?;
    Ok(format!("{} is open.", folder.display()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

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
            Err(SystemError::NotAFolder(_))
        ));
        assert!(matches!(
            open_folder(&dir.path().join("missing").to_string_lossy()),
            Err(SystemError::NotAFolder(_))
        ));
        assert!(matches!(
            open_folder("relative"),
            Err(SystemError::NotAbsolute(_))
        ));
    }
}
