//! Windows: the shortcuts of the Start menu, the user's and every user's.

use std::path::Path;

use known_folders::{KnownFolder, get_known_folder_path};

use super::contract::AppList;
use crate::apps::{APPS_MAX, App};
use crate::error::SystemError;

/// Folders of the Start menu gone down at most: its groups are one or two
/// levels deep.
const DEPTH_MAX: usize = 4;

/// Words of a shortcut that removes its program: never offered.
const REMOVERS: [&str; 3] = ["uninstall", "désinstall", "desinstall"];

/// The system's applications.
pub(super) struct SystemApps;

impl AppList for SystemApps {
    fn apps(&self) -> Result<Vec<App>, SystemError> {
        let mut apps = Vec::new();
        for folder in [KnownFolder::Programs, KnownFolder::CommonPrograms]
            .into_iter()
            .filter_map(get_known_folder_path)
        {
            gather(&folder, 0, &mut apps);
        }
        if apps.is_empty() {
            return Err(SystemError::Unavailable(
                "the Start menu's list of applications",
            ));
        }
        apps.sort_by(|a, b| a.name.cmp(&b.name));
        apps.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
        Ok(apps)
    }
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
        let lower = name.to_lowercase();
        if kind.is_file() && is_shortcut && !REMOVERS.iter().any(|word| lower.contains(word)) {
            apps.push(App {
                name,
                shortcut: path,
            });
        }
    }
}
