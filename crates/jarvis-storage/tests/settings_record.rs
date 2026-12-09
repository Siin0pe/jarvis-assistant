//! `settings.update` and `theme.select` recorded in `config.toml` (JAR-149):
//! the keys that changed, and nothing else of the file.

use std::collections::BTreeMap;
use std::path::Path;

use jarvis_protocol::{
    Appearance, CoreSettings, Lang, PluginId, QuietHours, SettingsStore, ShortcutAction, Theme,
    UpdateChannel,
};
use jarvis_storage::{Config, ConfigStore};

const WRITTEN: &str = "# My Jarvis\n\n[settings]\n# Answers in English.\nlanguage = \"en\"\n\
                       # Quick to give up.\nidleTimeoutMs = 5000\n";

#[expect(
    clippy::unwrap_used,
    reason = "test helper: a file the test wrote must read back"
)]
fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// The settings as the file above reads.
fn recorded() -> CoreSettings {
    CoreSettings {
        language: Lang::En,
        idle_timeout_ms: 5_000,
        ..CoreSettings::default()
    }
}

#[test]
fn only_the_changed_keys_are_written_and_the_comments_stay() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, WRITTEN).unwrap();
    let store = ConfigStore::new(&path);
    let settings = CoreSettings {
        idle_timeout_ms: 9_000,
        thinking: true,
        ..recorded()
    };

    store.save_settings(&settings).unwrap();
    assert_eq!(
        read(&path),
        "# My Jarvis\n\n[settings]\n# Answers in English.\nlanguage = \"en\"\n\
         # Quick to give up.\nidleTimeoutMs = 9000\nthinking = true\n"
    );
    assert_eq!(Config::load(&path).unwrap().settings, settings);
}

#[test]
fn a_value_set_then_cleared_leaves_the_file_as_it_was() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, WRITTEN).unwrap();
    let store = ConfigStore::new(&path);
    let with = CoreSettings {
        input_device: Some("usb-mic".into()),
        quiet_hours: Some(QuietHours {
            start_min: 1_320,
            end_min: 420,
        }),
        voices: BTreeMap::from([(Lang::Fr, "pocket-fr-estelle".to_owned())]),
        ..recorded()
    };

    store.save_settings(&with).unwrap();
    let text = read(&path);
    assert!(text.contains("inputDevice = \"usb-mic\"\n"), "{text}");
    // A table of the settings is one inline key under `[settings]`.
    assert!(
        text.contains("voices = { fr = \"pocket-fr-estelle\" }\n"),
        "{text}"
    );
    assert_eq!(Config::load(&path).unwrap().settings, with);

    // `None` is no key: removed, it reads back as `None`. An empty table
    // stays a key (`voices = {}`).
    store.save_settings(&recorded()).unwrap();
    assert_eq!(read(&path), format!("{WRITTEN}voices = {{}}\n"));
    assert_eq!(Config::load(&path).unwrap().settings, recorded());
}

#[test]
fn the_revision_and_the_shortcuts_are_never_written_here() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, WRITTEN).unwrap();
    let store = ConfigStore::new(&path);
    store
        .save_shortcut(ShortcutAction::Wake, "Alt+Space")
        .unwrap();
    let before = read(&path);
    let mut settings = recorded();
    settings.revision = 7;
    settings.shortcuts.wake = "Control+KeyJ".into();

    store.save_settings(&settings).unwrap();
    assert_eq!(read(&path), before, "the keys shortcut.set gave are kept");
}

#[test]
fn the_theme_is_recorded_and_read_back() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, WRITTEN).unwrap();
    let store = ConfigStore::new(&path);
    let mail = Theme {
        plugin_id: Some(PluginId::new("jarvis.mail")),
        appearance: Appearance::Light,
    };

    store.save_theme(&mail).unwrap();
    let text = read(&path);
    assert!(text.starts_with(WRITTEN), "{text}");
    assert!(
        text.ends_with("\n[theme]\npluginId = \"jarvis.mail\"\nappearance = \"light\"\n"),
        "{text}"
    );
    assert_eq!(Config::load(&path).unwrap().theme, mail);

    // Back to the Jarvis colors: `pluginId` goes.
    store.save_theme(&Theme::default()).unwrap();
    let text = read(&path);
    assert!(!text.contains("pluginId"), "{text}");
    assert_eq!(Config::load(&path).unwrap().theme, Theme::default());
}

#[test]
fn a_file_without_a_theme_reads_as_the_dark_jarvis_one() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, WRITTEN).unwrap();
    assert_eq!(Config::load(&path).unwrap().theme, Theme::default());
    assert_eq!(Theme::default().appearance, Appearance::Dark);

    // A key the table lacks takes its default.
    std::fs::write(&path, "[theme]\npluginId = \"jarvis.mail\"\n").unwrap();
    assert_eq!(
        Config::load(&path).unwrap().theme,
        Theme {
            plugin_id: Some(PluginId::new("jarvis.mail")),
            appearance: Appearance::Dark,
        }
    );
}

#[test]
fn a_config_saved_before_the_update_channel_takes_the_builds_channel() {
    // JAR-254: a file without `updateChannel` follows the channel the build
    // was compiled with; one that names a channel keeps it.
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "[settings]\nlanguage = \"en\"\n").unwrap();
    assert_eq!(
        Config::load(&path).unwrap().settings.update_channel,
        UpdateChannel::default()
    );

    std::fs::write(&path, "[settings]\nupdateChannel = \"beta\"\n").unwrap();
    assert_eq!(
        Config::load(&path).unwrap().settings.update_channel,
        UpdateChannel::Beta
    );
}

#[test]
fn an_unreadable_file_is_kept_and_the_record_fails() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "settings = [").unwrap();
    let store = ConfigStore::new(&path);
    let settings = CoreSettings {
        thinking: true,
        ..CoreSettings::default()
    };
    assert!(store.save_settings(&settings).is_err());
    assert!(store.save_theme(&Theme::default()).is_err());
    assert_eq!(read(&path), "settings = [");
}
