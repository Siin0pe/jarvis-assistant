//! The HUD's demo fixtures as files: the four `mock` modules that feed the
//! demo write what the HUD replays, and every write is read back (JAR-303).
//! A generator that writes no fixture, or one the HUD could not parse, fails
//! here instead of leaving the demo on the previous files.

use std::path::PathBuf;

use serde::Serialize;
use serde_json::Value;

/// The folder `name`s are written to, `TS_RS_EXPORT_DIR/<name>`, made when it
/// does not exist.
///
/// `.cargo/config.toml` sets `TS_RS_EXPORT_DIR` beside the HUD's bindings; a
/// missing one would leave the fixture unwritten, so the generator stops.
fn folder(name: &str) -> PathBuf {
    let root = std::env::var_os("TS_RS_EXPORT_DIR")
        .expect("TS_RS_EXPORT_DIR names the HUD's bindings folder");
    let dir = PathBuf::from(root).join(name);
    std::fs::create_dir_all(&dir).expect("the fixtures folder is created");
    dir
}

/// Writes each `(name, value)` as pretty JSON to `<folder>/<name>.json`, then
/// reads it back: the file the HUD loads is there, whole, and parses to the
/// value the generator built.
pub(super) fn write<T: Serialize>(folder_name: &str, items: &[(&str, T)]) {
    assert!(!items.is_empty(), "{folder_name} has no fixture to write");
    let dir = folder(folder_name);
    for (name, item) in items {
        let json = serde_json::to_string_pretty(item).expect("a fixture serializes") + "\n";
        let path = dir.join(format!("{name}.json"));
        std::fs::write(&path, &json).expect("a fixture is written");
        let written = std::fs::read_to_string(&path).expect("a fixture reads back");
        assert_eq!(written, json, "{} was written whole", path.display());
        let read: Value = serde_json::from_str(&written).expect("a fixture is valid JSON");
        assert_eq!(
            read,
            serde_json::to_value(item).expect("a fixture has a JSON form"),
            "{} reads back as its value",
            path.display()
        );
    }
}
