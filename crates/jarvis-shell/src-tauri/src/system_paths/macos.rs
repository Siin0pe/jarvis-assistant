//! macOS: the system, its shared libraries and configuration, the
//! programs, the user's keychains, and their SSH and GnuPG keys (decided
//! 2026-12-06, JAR-122). `/etc` is a link to `/private/etc`.

use std::path::{Path, PathBuf};

pub(super) fn protected_folders(home: Option<&Path>) -> Vec<PathBuf> {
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
