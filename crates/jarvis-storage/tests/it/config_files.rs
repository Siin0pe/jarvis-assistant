//! `config.toml` and `permissions.toml` read from disk: what is refused, and
//! what a missing or unreadable file gives.

use std::fs;

use jarvis_protocol::{Appearance, PluginId, Theme};
use jarvis_storage::{Config, StorageError, TomlErrorKind, load_permissions};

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
fn a_toml_error_names_its_line_without_the_text_of_the_line() {
    // The log writes the error's `Display`, and a `permissions.toml` line can
    // hold a path or an address: the message gives the file, the kind of
    // error and the line and column, never the text of the line.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("permissions.toml");
    let secret = "/home/alice/.ssh/id_rsa";
    fs::write(
        &path,
        format!("revision = 1\nvalidation = {secret}\nrules = []\n"),
    )
    .unwrap();

    let Err(error) = load_permissions(&path) else {
        panic!("expected a TOML read error");
    };
    let shown = error.to_string();
    assert!(!shown.contains(secret), "{shown}");
    assert!(shown.contains("syntax error"), "{shown}");
    assert!(shown.contains("line 2, column 14"), "{shown}");
    let file = path.display().to_string();
    assert!(shown.contains(file.as_str()), "{shown}");

    // The whole error keeps the faulty line for the message box, which the
    // user alone reads; the log gets the message above only.
    let details = error.toml_details().expect("the toml error is kept");
    assert!(details.to_string().contains(secret), "{details}");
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

#[test]
fn a_number_json_cannot_hold_is_refused_never_read_as_unset() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    for value in ["nan", "inf", "1979-05-27"] {
        fs::write(&path, format!("[settings]\ninputDevice = {value}\n")).unwrap();
        let Err(error) = Config::load(&path) else {
            panic!("{value} is refused");
        };
        assert!(
            matches!(
                error,
                StorageError::TomlRead {
                    kind: TomlErrorKind::InvalidValue,
                    ..
                }
            ),
            "{value}: {error}"
        );
        let details = error.toml_details().expect("the toml error is kept");
        assert!(details.to_string().contains("inputDevice"), "{details}");
    }
}

#[test]
fn a_wrong_setting_is_refused_by_the_name_of_its_key() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "[settings]\nidleTimeoutMs = \"soon\"\n").unwrap();
    let Err(error) = Config::load(&path) else {
        panic!("expected a TOML read error");
    };
    let details = error.toml_details().expect("the toml error is kept");
    assert!(details.to_string().contains("idleTimeoutMs"), "{details}");
}

#[test]
fn an_old_hide_upcoming_switch_keeps_the_sources_it_hid_hidden() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(
        &path,
        "[settings.display]\nhideUpcoming = true\n\n[connections.agenda-1]\nname = \"Google Agenda\"\nurl = \"https://calendarmcp.googleapis.com/mcp/v1\"\n",
    )
    .unwrap();
    assert_eq!(
        Config::load(&path)
            .unwrap()
            .settings
            .display
            .hidden_home_lines,
        [
            PluginId::new("jarvis.reminders"),
            PluginId::new("mcp:agenda-1"),
        ]
    );

    fs::write(&path, "[settings.display]\nhideUpcoming = false\n").unwrap();
    assert_eq!(
        Config::load(&path)
            .unwrap()
            .settings
            .display
            .hidden_home_lines,
        [] as [PluginId; 0]
    );
}
