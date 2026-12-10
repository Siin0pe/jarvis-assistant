//! Linux: the system's configuration, boot files and programs, the
//! packages' state, root's home, and the user's SSH and GnuPG keys
//! (decided 2026-12-06, JAR-122). `/bin`, `/sbin` and `/lib` may be links
//! into `/usr`: the gate resolves them.

use std::path::{Path, PathBuf};

pub(super) fn protected_folders(home: Option<&Path>) -> Vec<PathBuf> {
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
