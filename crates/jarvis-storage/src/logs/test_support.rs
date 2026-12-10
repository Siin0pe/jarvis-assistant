//! A helper shared by the tests of `logs` and `logs::files`.

use std::fs;
use std::path::Path;

use serde_json::Value;

/// The lines of a file, each parsed as JSON.
pub(super) fn lines(path: &Path) -> Vec<Value> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap_or_else(|err| panic!("{err}: {line:?}")))
        .collect()
}
