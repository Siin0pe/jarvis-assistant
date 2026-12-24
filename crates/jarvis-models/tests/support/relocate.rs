//! Helpers shared by the `ModelsRelocation` tests: a location with room to
//! spare and a file written with its folders.

#![allow(
    dead_code,
    clippy::unwrap_used,
    reason = "test support code, each test file using part of it"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jarvis_models::{DiskModelsLocation, FreeSpace};

fn plenty() -> FreeSpace {
    Arc::new(|_| Some(10_000_000_000))
}

pub(crate) fn disk_location(
    current: &Path,
    default: &Path,
    forbidden: &[PathBuf],
) -> DiskModelsLocation {
    DiskModelsLocation::new(
        current.to_path_buf(),
        default.to_path_buf(),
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
