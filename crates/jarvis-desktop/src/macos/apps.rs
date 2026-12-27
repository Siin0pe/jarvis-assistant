//! macOS: the application bundles of the system's and the user's folders.

use std::path::{Path, PathBuf};

use crate::apps::{APPS_MAX, App};
use crate::contract::AppCatalogue;
use crate::error::DesktopError;

/// Where the system keeps its applications and installs others. Safari sits
/// apart, in the volume macOS updates on its own.
const FOLDERS: [&str; 3] = [
    "/Applications",
    "/System/Applications",
    "/System/Cryptexes/App/System/Applications",
];

/// The user's own applications, in the home folder.
const USER_FOLDER: &str = "Applications";

/// Folders gone down at most: a suite or `Utilities` is one level deep.
const DEPTH_MAX: usize = 2;

/// The system's applications.
pub(crate) struct SystemApps;

impl AppCatalogue for SystemApps {
    fn apps(&self) -> Result<Vec<App>, DesktopError> {
        let mut apps = Vec::new();
        // The user's first: of two of one name, theirs is kept.
        let user = std::env::home_dir().map(|home| home.join(USER_FOLDER));
        for folder in user.into_iter().chain(FOLDERS.map(PathBuf::from)) {
            gather(&folder, 0, &mut apps);
        }
        if apps.is_empty() {
            return Err(DesktopError::Unavailable("the list of applications"));
        }
        Ok(apps)
    }
}

/// The `.app` bundles under `folder`, never what a bundle holds.
fn gather(folder: &Path, depth: usize, apps: &mut Vec<App>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        if apps.len() >= APPS_MAX {
            return;
        }
        let path = entry.path();
        let is_bundle = path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("app"));
        if is_bundle {
            // A link to a bundle is one: some installers only leave a link.
            if let Some(name) = path.file_stem().filter(|_| path.is_dir()) {
                apps.push(App {
                    name: name.to_string_lossy().into_owned(),
                    shortcut: path,
                });
            }
        } else if depth < DEPTH_MAX && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            gather(&path, depth + 1, apps);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::gather;

    #[test]
    fn a_bundle_is_listed_and_what_it_holds_is_not() {
        let dir = tempfile::tempdir().expect("a folder");
        for folder in ["Notes.app/Contents/Helper.app", "Suite/Draw.app", "Empty"] {
            fs::create_dir_all(dir.path().join(folder)).expect("created");
        }
        fs::write(dir.path().join("Fake.app"), "").expect("written");
        let mut apps = Vec::new();
        gather(dir.path(), 0, &mut apps);
        let mut names: Vec<_> = apps.into_iter().map(|app| app.name).collect();
        names.sort();
        assert_eq!(names, ["Draw", "Notes"]);
    }
}
