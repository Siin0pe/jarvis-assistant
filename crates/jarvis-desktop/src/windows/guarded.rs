//! Windows: the system folders the spec lists, from the Known Folders API
//! (`SHGetKnownFolderPath`) rather than from environment variables, which
//! any parent process can change, and the user's `.ssh`. A folder this
//! system lacks (no 32-bit `Program Files` on 32-bit Windows) is left out.
//! What runs by itself: the `PowerShell` profiles, in the documents wherever
//! they are, and the shells' files. The Startup folder is already protected, in
//! `Roaming\Microsoft`.

use std::path::{Path, PathBuf};

use known_folders::{KnownFolder, get_known_folder_path};

use crate::contract::GuardedPlaces;
use crate::shells;

/// What the system guards or runs by itself.
pub(crate) struct SystemGuarded;

impl GuardedPlaces for SystemGuarded {
    fn protected(&self, home: Option<&Path>) -> Vec<PathBuf> {
        let mut folders: Vec<_> = [
            KnownFolder::Windows,
            KnownFolder::ProgramFiles,
            KnownFolder::ProgramFilesX86,
            KnownFolder::ProgramData,
        ]
        .into_iter()
        .filter_map(get_known_folder_path)
        .collect();
        if let Some(roaming) = get_known_folder_path(KnownFolder::RoamingAppData) {
            folders.push(roaming.join("Microsoft"));
        }
        folders.extend(home.map(|home| home.join(".ssh")));
        folders
    }

    fn startup(&self, home: &Path) -> Vec<PathBuf> {
        let documents =
            get_known_folder_path(KnownFolder::Documents).unwrap_or_else(|| home.join("Documents"));
        ["PowerShell", "WindowsPowerShell"]
            .iter()
            .map(|name| documents.join(name))
            .chain(shells::startup_places(home, &home.join(".config")))
            .collect()
    }
}
