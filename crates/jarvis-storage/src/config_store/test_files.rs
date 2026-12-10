//! A `config.toml` in a fresh folder, for the tests of `config_store`.

use std::fs;

/// Writes `text` as a `config.toml` in a fresh temporary folder, and returns
/// the folder (kept alive by the caller) and the file.
pub(super) fn write(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, text).unwrap();
    (temp, path)
}
