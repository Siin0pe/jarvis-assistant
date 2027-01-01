//! macOS: the system, its shared libraries and configuration, the
//! programs, the user's keychains, and their SSH and GnuPG keys.
//! `/etc` is a link to `/private/etc`. What runs by itself: the user's
//! launch agents and the shells' files.

use std::path::{Path, PathBuf};

use crate::contract::GuardedPlaces;
use crate::shells;

/// What the system guards or runs by itself.
pub(crate) struct SystemGuarded;

impl GuardedPlaces for SystemGuarded {
    fn protected(&self, home: Option<&Path>) -> Vec<PathBuf> {
        let mut folders: Vec<_> = [
            "/System",
            "/Library",
            "/usr",
            "/bin",
            "/sbin",
            "/private/etc",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        if let Some(home) = home {
            folders.extend([
                home.join("Library").join("Keychains"),
                home.join(".ssh"),
                home.join(".gnupg"),
            ]);
        }
        folders
    }

    fn startup(&self, home: &Path) -> Vec<PathBuf> {
        std::iter::once(home.join("Library").join("LaunchAgents"))
            .chain(shells::startup_places(home, &home.join(".config")))
            .collect()
    }
}
