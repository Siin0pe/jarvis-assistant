//! Linux: the system's configuration, boot files and programs, the
//! packages' state, root's home, and the user's SSH and GnuPG keys.
//! `/bin`, `/sbin` and `/lib` may be links into `/usr`: the gate
//! resolves them. What runs by itself: the desktop's autostart entries, the
//! user's systemd units and their environment, and the shells' files.

use std::path::{Path, PathBuf};

use crate::contract::GuardedPlaces;
use crate::shells;

/// What the system guards or runs by itself.
pub(crate) struct SystemGuarded;

impl GuardedPlaces for SystemGuarded {
    fn protected(&self, home: Option<&Path>) -> Vec<PathBuf> {
        let mut folders: Vec<_> = [
            "/etc", "/boot", "/usr", "/bin", "/sbin", "/lib", "/var/lib", "/root",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect();
        if let Some(home) = home {
            folders.extend([home.join(".ssh"), home.join(".gnupg")]);
        }
        folders
    }

    fn startup(&self, home: &Path) -> Vec<PathBuf> {
        let config = dirs::config_dir().unwrap_or_else(|| home.join(".config"));
        let data = dirs::data_dir().unwrap_or_else(|| home.join(".local").join("share"));
        [
            config.join("autostart"),
            config.join("systemd").join("user"),
            config.join("environment.d"),
            data.join("systemd").join("user"),
        ]
        .into_iter()
        .chain(shells::startup_places(home, &config))
        .collect()
    }
}
