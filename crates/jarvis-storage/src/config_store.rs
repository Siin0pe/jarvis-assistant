//! [`ConfigStore`]: records the changes made while Jarvis runs in
//! `config.toml`: the active model profile, behind the protocol's
//! [`ProfileStore`] port, for the core's `ProfileManager` (JAR-43), and the
//! settings changed by a command, behind [`SettingsStore`], for the
//! orchestrator (`voice.output`, JAR-102; `settings.update` and
//! `theme.select`, JAR-149) and the shell (`shortcut.set`, JAR-109). The
//! file is read whole at start ([`Config::into_parts`]).

use std::path::PathBuf;

use jarvis_protocol::{
    CoreSettings, ModelProfileId, ProfileStore, SettingsStore, ShortcutAction, StoreError, Theme,
};
use parking_lot::Mutex;
use serde::Serialize;
use toml_edit::{DocumentMut, InlineTable, Item, Table};

use crate::StorageError;
use crate::config::{self, Config, edit};

/// The settings `save_settings` never writes: `revision` is counted while
/// Jarvis runs, the shortcuts' keys are recorded one by one by
/// `save_shortcut`.
const SETTINGS_NOT_RECORDED: [&str; 2] = ["revision", "shortcuts"];

/// Every key of a [`Theme`]: `pluginId` is left out of its serialized form
/// when `None`, and must then be removed from the file.
const THEME_KEYS: [&str; 2] = ["pluginId", "appearance"];

/// The records of one `config.toml`.
///
/// Each record changes one key and leaves the rest of the file as it was:
/// its comments, its layout, and the settings it leaves out, which keep
/// following the defaults of later versions. The records are made one at a
/// time, whichever port they come through: Windows refuses two renames over
/// the same file at once, and two read-change-write cycles at once would
/// lose one change.
#[derive(Debug)]
pub struct ConfigStore {
    path: PathBuf,
    write: Mutex<()>,
}

impl ConfigStore {
    /// Records in the `config.toml` at `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            write: Mutex::new(()),
        }
    }

    /// Reads the file, applies `change` to its document and writes it back
    /// atomically, one record at a time. A file Jarvis could not start from
    /// is refused, never overwritten.
    fn record(&self, change: impl FnOnce(&mut DocumentMut, &Config)) -> Result<(), StoreError> {
        let _one_at_a_time = self.write.lock();
        let storage_error = |err: StorageError| StoreError::Write(err.to_string());
        // Read once: the text checked is the text edited.
        let text = config::read_text(&self.path)
            .map_err(storage_error)?
            .unwrap_or_default();
        let config = config::parse_toml::<Config>(&self.path, &text).map_err(storage_error)?;
        let mut document: DocumentMut = text.parse().map_err(|err: toml_edit::TomlError| {
            StoreError::Write(format!("{}: {err}", self.path.display()))
        })?;
        change(&mut document, &config);
        config::write_text(&self.path, &document.to_string()).map_err(storage_error)
    }
}

impl ProfileStore for ConfigStore {
    fn save_active(&self, profile: &ModelProfileId) -> Result<(), StoreError> {
        self.record(|document, _| {
            edit::set_value(
                document.as_table_mut(),
                "activeProfile",
                toml_edit::Value::from(profile.as_str()),
            );
        })
    }
}

impl SettingsStore for ConfigStore {
    fn save_voice_output(&self, enabled: bool) -> Result<(), StoreError> {
        self.record(|document, _| {
            if let Some(settings) =
                table_in(document.as_item_mut(), "settings").and_then(Item::as_table_like_mut)
            {
                edit::set_value(settings, "voiceOutput", toml_edit::Value::from(enabled));
            }
        })
    }

    fn save_shortcut(&self, action: ShortcutAction, keys: &str) -> Result<(), StoreError> {
        self.record(|document, _| {
            if let Some(shortcuts) = table_in(document.as_item_mut(), "settings")
                .and_then(|settings| table_in(settings, "shortcuts"))
                .and_then(Item::as_table_like_mut)
            {
                edit::set_value(shortcuts, action.as_str(), toml_edit::Value::from(keys));
            }
        })
    }

    fn save_settings(&self, settings: &CoreSettings) -> Result<(), StoreError> {
        let after = toml_table(settings)?;
        let mut failed = None;
        self.record(|document, file| {
            // Compared with the settings the file holds now, its defaults
            // filled: a key it leaves out is written only when it changes.
            let before = match toml_table(&file.settings) {
                Ok(before) => before,
                Err(err) => {
                    failed = Some(err);
                    return;
                }
            };
            let changed = edit::changed_keys(&before, &after)
                .into_iter()
                .filter(|key| !SETTINGS_NOT_RECORDED.contains(key));
            if let Some(table) =
                table_in(document.as_item_mut(), "settings").and_then(Item::as_table_like_mut)
            {
                edit::write_keys(table, &after, changed);
            }
        })?;
        failed.map_or(Ok(()), Err)
    }

    fn save_autostart_asked(&self) -> Result<(), StoreError> {
        self.record(|document, _| {
            edit::set_value(
                document.as_table_mut(),
                "autostartAsked",
                toml_edit::Value::from(true),
            );
        })
    }

    fn save_theme(&self, theme: &Theme) -> Result<(), StoreError> {
        let theme = toml_table(theme)?;
        self.record(|document, _| {
            if let Some(table) =
                table_in(document.as_item_mut(), "theme").and_then(Item::as_table_like_mut)
            {
                edit::write_keys(table, &theme, THEME_KEYS);
            }
        })
    }
}

/// `value` as a TOML table, as `config.toml` holds it.
fn toml_table<T: Serialize>(value: &T) -> Result<toml::Table, StoreError> {
    toml::Table::try_from(value).map_err(|err| StoreError::Write(err.to_string()))
}

/// The table `key` of `parent`, created when missing: inline in an inline
/// table, else a standard one, implicit so that it gets a header only once
/// it holds a value. `None` when `parent` is no table, which `Config::load`,
/// run first, refuses.
fn table_in<'a>(parent: &'a mut Item, key: &str) -> Option<&'a mut Item> {
    let new = if parent.is_inline_table() {
        Item::Value(InlineTable::new().into())
    } else {
        let mut table = Table::new();
        table.set_implicit(true);
        Item::Table(table)
    };
    Some(parent.as_table_like_mut()?.entry(key).or_insert(new))
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_protocol::{CoreSettings, Lang, ModelProfile, ProfileKind, Shortcuts};

    fn profile(name: &str) -> ModelProfile {
        ModelProfile {
            name: ModelProfileId::new(name),
            kind: ProfileKind::Standard,
            base_url: "http://127.0.0.1:8080".into(),
            model: "model.gguf".into(),
            mmproj: None,
            ctx_size: 32_768,
            local: true,
        }
    }

    fn saved_config(path: &std::path::Path) -> Config {
        let config = Config {
            active_profile: None,
            settings: CoreSettings {
                language: Lang::En,
                ..CoreSettings::default()
            },
            profiles: vec![profile("standard"), profile("light")],
            theme: Theme::default(),
            autostart_asked: false,
        };
        config.save(path).unwrap();
        config
    }

    #[test]
    fn records_the_active_one_and_keeps_the_rest() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let before = saved_config(&path);
        let store = ConfigStore::new(&path);

        store.save_active(&ModelProfileId::new("light")).unwrap();
        let after = Config::load(&path).unwrap();
        assert_eq!(after.active_profile, Some(ModelProfileId::new("light")));
        // Everything else in the file is kept.
        assert_eq!(after.settings, before.settings);
        assert_eq!(after.profiles, before.profiles);
    }

    #[test]
    fn an_unreadable_file_is_an_error_and_is_kept() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(&path, "activeProfile = [").unwrap();
        let store = ConfigStore::new(&path);
        assert!(matches!(
            store.save_active(&ModelProfileId::new("light")),
            Err(StoreError::Write(_))
        ));
        assert!(matches!(
            store.save_voice_output(false),
            Err(StoreError::Write(_))
        ));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "activeProfile = [");
    }

    #[test]
    fn records_made_at_once_all_succeed() {
        // Without the lock, Windows refuses some of the renames.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        saved_config(&path);
        let store = ConfigStore::new(&path);
        std::thread::scope(|scope| {
            for name in ["standard", "light"].iter().cycle().take(16) {
                let store = &store;
                scope.spawn(move || {
                    for _ in 0..10 {
                        store.save_active(&ModelProfileId::new(*name)).unwrap();
                    }
                });
            }
        });
        assert!(Config::load(&path).unwrap().active_profile.is_some());
    }

    #[test]
    fn records_the_voice_output_and_keeps_the_rest() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let before = saved_config(&path);
        let store = ConfigStore::new(&path);

        store.save_voice_output(false).unwrap();
        let after = Config::load(&path).unwrap();
        assert!(!after.settings.voice_output);
        assert_eq!(
            after.settings,
            CoreSettings {
                voice_output: false,
                ..before.settings
            }
        );
        assert_eq!(after.profiles, before.profiles);

        store.save_voice_output(true).unwrap();
        assert!(Config::load(&path).unwrap().settings.voice_output);
    }

    #[test]
    fn a_record_keeps_the_comments_and_the_keys_left_out() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let written = "# My Jarvis\n\n[settings]\n# Answers in English.\nlanguage = \"en\"\n";
        std::fs::write(&path, written).unwrap();
        let store = ConfigStore::new(&path);

        store.save_voice_output(false).unwrap();
        store.save_active(&ModelProfileId::new("light")).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text,
            "activeProfile = \"light\"\n# My Jarvis\n\n[settings]\n# Answers in English.\n\
             language = \"en\"\nvoiceOutput = false\n"
        );
        // A default the file left out stays out: a later version's default
        // still reaches it.
        assert!(!text.contains("followUpMs"), "{text}");
    }

    #[test]
    fn a_record_keeps_the_comment_above_the_active_profile() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(
            &path,
            "# the profile I use\nactiveProfile = \"standard\"\n\n[settings]\nlanguage = \"en\"\n",
        )
        .unwrap();

        ConfigStore::new(&path)
            .save_active(&ModelProfileId::new("light"))
            .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("# the profile I use\nactiveProfile = \"light\"\n"),
            "{text}"
        );
    }

    #[test]
    fn a_record_keeps_the_comment_above_the_voice_output() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(
            &path,
            "[settings]\n# he asked me to stay quiet at night\nvoiceOutput = true\n",
        )
        .unwrap();

        ConfigStore::new(&path).save_voice_output(false).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("# he asked me to stay quiet at night\nvoiceOutput = false\n"),
            "{text}"
        );
    }

    #[test]
    fn a_shortcut_record_keeps_the_comment_above_it() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(
            &path,
            "[settings]\n\n[settings.shortcuts]\n# my own keys\npause = \"Alt+Shift+KeyP\"\n",
        )
        .unwrap();

        ConfigStore::new(&path)
            .save_shortcut(ShortcutAction::Pause, "Control+KeyP")
            .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.contains("# my own keys\npause = \"Control+KeyP\"\n"),
            "{text}"
        );
    }

    #[test]
    fn a_record_keeps_the_comment_above_the_autostart_answer() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(
            &path,
            "# I answered when it first started\nautostartAsked = false\n[settings]\nlanguage = \"en\"\n",
        )
        .unwrap();

        ConfigStore::new(&path).save_autostart_asked().unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(
            text.starts_with("# I answered when it first started\nautostartAsked = true\n"),
            "{text}"
        );
    }

    #[test]
    fn a_record_in_a_missing_file_creates_it() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        ConfigStore::new(&path).save_voice_output(false).unwrap();
        assert!(!Config::load(&path).unwrap().settings.voice_output);
    }

    #[test]
    fn a_record_in_an_inline_settings_table_stays_inline() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(&path, "settings = { language = \"en\" }\n").unwrap();
        ConfigStore::new(&path).save_voice_output(false).unwrap();
        let config = Config::load(&path).unwrap();
        assert!(!config.settings.voice_output);
        assert_eq!(config.settings.language, Lang::En);
    }

    #[test]
    fn records_the_answer_about_the_start_with_the_computer() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(&path, "# My Jarvis\n[settings]\nlanguage = \"en\"\n").unwrap();
        assert!(!Config::load(&path).unwrap().autostart_asked);

        ConfigStore::new(&path).save_autostart_asked().unwrap();
        assert!(Config::load(&path).unwrap().autostart_asked);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "autostartAsked = true\n# My Jarvis\n[settings]\nlanguage = \"en\"\n"
        );
    }

    #[test]
    fn records_one_shortcut_and_keeps_the_rest() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let written = "# My Jarvis\n[settings]\nlanguage = \"en\"\n";
        std::fs::write(&path, written).unwrap();
        let store = ConfigStore::new(&path);

        store
            .save_shortcut(ShortcutAction::Pause, "Alt+Shift+KeyP")
            .unwrap();
        store
            .save_shortcut(ShortcutAction::Wake, "Alt+Space")
            .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(
            text,
            "# My Jarvis\n[settings]\nlanguage = \"en\"\n\n[settings.shortcuts]\n\
             pause = \"Alt+Shift+KeyP\"\nwake = \"Alt+Space\"\n"
        );
        // The shortcut left out keeps following the default.
        let settings = Config::load(&path).unwrap().settings;
        assert_eq!(
            settings.shortcuts,
            Shortcuts {
                wake: "Alt+Space".into(),
                pause: "Alt+Shift+KeyP".into(),
                ..Shortcuts::default()
            }
        );
        assert_eq!(settings.language, Lang::En);
    }

    #[test]
    fn a_shortcut_recorded_in_a_missing_or_inline_file() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let store = ConfigStore::new(&path);
        store
            .save_shortcut(ShortcutAction::Stop, "Alt+KeyS")
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "[settings.shortcuts]\nstop = \"Alt+KeyS\"\n"
        );

        std::fs::write(&path, "settings = { language = \"en\" }\n").unwrap();
        store
            .save_shortcut(ShortcutAction::Stop, "Alt+KeyS")
            .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("settings = {"), "{text}");
        let settings = Config::load(&path).unwrap().settings;
        assert_eq!(settings.shortcuts.stop, "Alt+KeyS");
        assert_eq!(settings.language, Lang::En);
    }

    #[test]
    fn a_profile_and_a_setting_recorded_at_once_are_both_kept() {
        // One lock for both ports: a profile switch and `voice.output` at
        // the same time each read, change and write the whole file.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        saved_config(&path);
        let store = ConfigStore::new(&path);
        std::thread::scope(|scope| {
            let store = &store;
            scope.spawn(move || {
                for _ in 0..50 {
                    store.save_active(&ModelProfileId::new("light")).unwrap();
                }
            });
            scope.spawn(move || {
                for _ in 0..50 {
                    store.save_voice_output(false).unwrap();
                }
            });
        });
        let after = Config::load(&path).unwrap();
        assert_eq!(after.active_profile, Some(ModelProfileId::new("light")));
        assert!(!after.settings.voice_output);
    }
}
