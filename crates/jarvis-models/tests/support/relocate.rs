//! Helpers shared by the `ModelsRelocation` tests: a location with room to
//! spare and a file written with its folders.

#![expect(
    clippy::unwrap_used,
    reason = "test support code: a failed unwrap is a failed test"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_models::{CurrentFolder, DefaultFolder, DiskModelsLocation, FreeSpace};

fn plenty() -> FreeSpace {
    Arc::new(|_| Some(10_000_000_000))
}

pub(crate) fn disk_location(
    current: &Path,
    default: &Path,
    forbidden: &[PathBuf],
) -> DiskModelsLocation {
    DiskModelsLocation::new(
        CurrentFolder::new(current),
        DefaultFolder::new(default),
        forbidden.to_vec(),
    )
    .with_free_space(plenty())
}

pub(crate) fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}
