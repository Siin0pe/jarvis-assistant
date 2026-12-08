//! More `ConfigStore` records (JAR-212): a record in a file that does not
//! exist yet, a file the start would refuse, and the keys a record leaves
//! alone.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use jarvis_protocol::{
    Appearance, CoreSettings, Lang, PluginId, SettingsStore, ShortcutAction, Theme,
};
use jarvis_storage::{Config, ConfigStore};

const WRITTEN: &str = "# My Jarvis\n\n[settings]\n# Answers in English.\nlanguage = \"en\"\n\
                       # Quick to give up.\nidleTimeoutMs = 5000\n";

fn recorded() -> CoreSettings {
    CoreSettings {
        language: Lang::En,
        idle_timeout_ms: 5_000,
        ..CoreSettings::default()
    }
}

#[expect(
    clippy::unwrap_used,
    reason = "test helper: a file the test wrote must read back"
)]
fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn a_setting_recorded_in_a_missing_file_creates_the_settings_table() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let settings = CoreSettings {
        thinking: true,
        ..CoreSettings::default()
    };

    ConfigStore::new(&path).save_settings(&settings).unwrap();
    // Only the key that differs from the defaults is written: the others
    // stay out, so a later version's default still reaches them.
    assert_eq!(read(&path), "[settings]\nthinking = true\n");
    assert_eq!(Config::load(&path).unwrap().settings, settings);
}

#[test]
fn a_theme_recorded_in_a_missing_file_creates_the_theme_table() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    let theme = Theme {
        plugin_id: None,
        appearance: Appearance::Light,
    };

    ConfigStore::new(&path).save_theme(&theme).unwrap();
    assert_eq!(read(&path), "[theme]\nappearance = \"light\"\n");
    assert_eq!(Config::load(&path).unwrap().theme, theme);
}

#[test]
fn recording_the_same_settings_leaves_the_file_untouched() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, WRITTEN).unwrap();

    ConfigStore::new(&path).save_settings(&recorded()).unwrap();
    assert_eq!(read(&path), WRITTEN);
}

#[test]
fn a_setting_left_out_of_the_file_is_written_only_once_it_changes() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(
        &path,
        "# Answers in English.\n[settings]\nlanguage = \"en\"\n",
    )
    .unwrap();
    let settings = CoreSettings {
        language: Lang::En,
        thinking: true,
        ..CoreSettings::default()
    };

    ConfigStore::new(&path).save_settings(&settings).unwrap();
    assert_eq!(
        read(&path),
        "# Answers in English.\n[settings]\nlanguage = \"en\"\nthinking = true\n"
    );
    assert!(
        !read(&path).contains("idleTimeoutMs"),
        "a default was written"
    );
}

#[test]
fn a_setting_written_into_an_inline_settings_table_stays_inline() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "settings = { language = \"en\" }\n").unwrap();
    let settings = CoreSettings {
        language: Lang::En,
        thinking: true,
        ..CoreSettings::default()
    };

    ConfigStore::new(&path).save_settings(&settings).unwrap();
    let text = read(&path);
    assert!(text.starts_with("settings = {"), "{text}");
    assert_eq!(Config::load(&path).unwrap().settings, settings);
}

#[test]
fn a_hand_edited_file_the_start_would_refuse_is_kept_not_overwritten() {
    // Valid TOML, but not a `Config`: a record must not write over it.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, "activeProfile = 5\n").unwrap();
    let store = ConfigStore::new(&path);

    let err = store
        .save_shortcut(ShortcutAction::Wake, "Alt+Space")
        .unwrap_err();
    assert!(err.to_string().contains("config.toml"), "{err}");
    assert_eq!(read(&path), "activeProfile = 5\n");
}

#[test]
fn a_theme_recorded_again_keeps_the_keys_it_does_not_change() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(&path, WRITTEN).unwrap();
    let store = ConfigStore::new(&path);

    store
        .save_theme(&Theme {
            plugin_id: None,
            appearance: Appearance::Light,
        })
        .unwrap();
    store
        .save_theme(&Theme {
            plugin_id: Some(PluginId::new("jarvis.mail")),
            appearance: Appearance::Light,
        })
        .unwrap();
    let text = read(&path);
    assert!(text.contains("pluginId = \"jarvis.mail\""), "{text}");
    assert!(text.contains("appearance = \"light\""), "{text}");
    assert_eq!(
        Config::load(&path).unwrap().theme,
        Theme {
            plugin_id: Some(PluginId::new("jarvis.mail")),
            appearance: Appearance::Light,
        }
    );
}

#[test]
fn a_voice_change_edits_the_voices_table_key_by_key() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    fs::write(
        &path,
        "[settings]\n\n[settings.voices]\n# my French voice\nfr = \"a\"\nen = \"b\"\n",
    )
    .unwrap();
    let settings = CoreSettings {
        voices: BTreeMap::from([(Lang::Fr, "c".to_owned())]),
        ..CoreSettings::default()
    };

    ConfigStore::new(&path).save_settings(&settings).unwrap();
    let text = read(&path);
    // The table is edited key by key: its comment stays, the voice the new
    // settings leave out goes.
    assert!(text.contains("# my French voice\nfr = \"c\"\n"), "{text}");
    assert!(!text.contains("en = \"b\""), "{text}");
    assert_eq!(
        Config::load(&path).unwrap().settings.voices,
        settings.voices
    );
}
