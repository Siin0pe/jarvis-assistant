//! `config.toml` and `permissions.toml` read from disk: what is refused, and
//! what a missing or unreadable file gives (JAR-212).

use std::fs;

use jarvis_protocol::{Appearance, Theme};
use jarvis_storage::{Config, StorageError};

#[test]
fn invalid_toml_names_the_file_it_could_not_read() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "activeProfile = [\n").unwrap();

    let Err(StorageError::TomlRead { path: named, .. }) = Config::load(&path) else {
        panic!("expected a TOML read error");
    };
    assert_eq!(named, path);
}

#[test]
fn a_folder_where_the_config_should_be_is_an_io_error() {
    // `read_text` only turns `NotFound` into "no file": a folder is an
    // error, never the default configuration.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::create_dir(&path).unwrap();

    let Err(StorageError::Io { path: named, .. }) = Config::load(&path) else {
        panic!("expected an I/O error");
    };
    assert_eq!(named, path);
}

#[test]
fn an_unknown_theme_key_is_refused() {
    // The theme goes through `with_defaults`: a key it does not know is
    // still refused by `Theme`, never ignored.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "[theme]\nunknown = 1\n").unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(StorageError::TomlRead { .. })
    ));
}

#[test]
fn a_settings_table_that_is_not_a_table_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "settings = 1\n").unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(StorageError::TomlRead { .. })
    ));
}

#[test]
fn an_unknown_key_in_a_nested_settings_table_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(
        &path,
        "[settings.quietHours]\nstartMin = 1\nendMin = 2\nextra = 3\n",
    )
    .unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(StorageError::TomlRead { .. })
    ));
}

#[test]
fn an_active_profile_that_is_not_a_name_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "activeProfile = 5\n").unwrap();
    assert!(matches!(
        Config::load(&path),
        Err(StorageError::TomlRead { .. })
    ));
}

#[test]
fn saving_into_a_missing_folder_names_the_file_it_could_not_write() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("no-such-folder").join("config.toml");
    let Err(StorageError::Io { path: named, .. }) = Config::default().save(&path) else {
        panic!("expected an I/O error");
    };
    assert_eq!(named, path);
    assert!(!path.exists(), "a failed save leaves no file");
}

#[test]
fn a_theme_the_file_lacks_appearance_for_keeps_the_dark_one() {
    // A key the theme table lacks takes its default, so an older file stays
    // readable; a present one wins.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "[theme]\npluginId = \"jarvis.mail\"\n").unwrap();
    assert_eq!(
        Config::load(&path).unwrap().theme.appearance,
        Appearance::Dark
    );

    fs::write(&path, "[theme]\nappearance = \"light\"\n").unwrap();
    let theme: Theme = Config::load(&path).unwrap().theme;
    assert_eq!(theme.appearance, Appearance::Light);
    assert_eq!(theme.plugin_id, None);
}
