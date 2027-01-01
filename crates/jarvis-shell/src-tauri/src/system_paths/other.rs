//! Any other system: the user's `.ssh` only, and the shells' files.

use std::path::{Path, PathBuf};

use super::shells;

pub(super) fn protected_folders(home: Option<&Path>) -> Vec<PathBuf> {
    home.map(|home| home.join(".ssh")).into_iter().collect()
}

pub(super) fn startup_places(home: &Path) -> Vec<PathBuf> {
    shells::startup_places(home, &home.join(".config")).collect()
}
