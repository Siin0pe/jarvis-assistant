//! What the shells run when a terminal opens or a session starts: the
//! startup files their manuals list. Any of them may be on any system, as
//! Git Bash is on Windows.

use std::path::{Path, PathBuf};

/// The files `bash` and `zsh` read in the user's home.
const IN_HOME: [&str; 10] = [
    ".profile",
    ".bash_profile",
    ".bash_login",
    ".bashrc",
    ".bash_logout",
    ".zshenv",
    ".zprofile",
    ".zshrc",
    ".zlogin",
    ".zlogout",
];

/// The folders `fish` and `PowerShell` read in the configuration folder.
const IN_CONFIG: [&str; 2] = ["fish", "powershell"];

/// The shells' startup files and folders, in `home` and in `config`, the
/// user's configuration folder.
pub(crate) fn startup_places(home: &Path, config: &Path) -> impl Iterator<Item = PathBuf> {
    let in_home = IN_HOME.iter().map(|name| home.join(name));
    in_home.chain(IN_CONFIG.iter().map(|name| config.join(name)))
}
