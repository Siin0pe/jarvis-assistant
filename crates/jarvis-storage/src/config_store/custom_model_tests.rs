//! The GGUF file the user brought (`profile.add`, JAR-265): its absolute
//! path, written alone under `customModel` and read back beside the rest of
//! the file.

use std::fs;

use jarvis_protocol::ProfileStore;

use super::*;

fn write(text: &str) -> (tempfile::TempDir, std::path::PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, text).unwrap();
    (temp, path)
}

#[test]
fn a_file_with_no_key_has_no_brought_model() {
    let (_temp, path) = write("[settings]\nlanguage = \"en\"\n");
    assert_eq!(Config::load(&path).unwrap().custom_model, None);
}

#[test]
fn the_path_is_recorded_alone_and_read_back() {
    let original = "# my own notes\nautostartAsked = true\n\n[settings]\nlanguage = \"en\"\n";
    let (_temp, path) = write(original);
    let store = ConfigStore::new(&path);

    store
        .save_custom_model("/home/me/models/mine.gguf")
        .unwrap();

    let text = fs::read_to_string(&path).unwrap();
    assert!(
        text.contains("customModel = \"/home/me/models/mine.gguf\""),
        "{text}"
    );
    assert!(
        text.starts_with("# my own notes\nautostartAsked = true\n"),
        "{text}"
    );
    let config = Config::load(&path).unwrap();
    assert_eq!(
        config.custom_model.as_deref(),
        Some("/home/me/models/mine.gguf")
    );
    assert_eq!(config.settings.language, jarvis_protocol::Lang::En);
    // Bringing another file replaces the path, it does not add a key.
    store
        .save_custom_model("/home/me/models/other.gguf")
        .unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(text.matches("customModel").count(), 1, "{text}");
    assert_eq!(
        Config::load(&path).unwrap().custom_model.as_deref(),
        Some("/home/me/models/other.gguf")
    );
}

#[test]
fn a_path_with_a_windows_separator_round_trips() {
    let (_temp, path) = write("[settings]\nlanguage = \"en\"\n");

    ConfigStore::new(&path)
        .save_custom_model(r"C:\Users\me\models\mine.gguf")
        .unwrap();

    assert_eq!(
        Config::load(&path).unwrap().custom_model.as_deref(),
        Some(r"C:\Users\me\models\mine.gguf")
    );
}
