//! Any other system: the user's `.ssh` only.

use std::path::{Path, PathBuf};

pub(super) fn protected_folders(home: Option<&Path>) -> Vec<PathBuf> {
    home.map(|home| home.join(".ssh")).into_iter().collect()
}
