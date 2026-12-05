//! [`ConfigStore`]: records the changes made while Jarvis runs in
//! `config.toml`: the active model profile, behind the protocol's
//! [`ProfileStore`] port, for the core's `ProfileManager` (JAR-43), and the
//! settings changed by a command, behind [`SettingsStore`], for the
//! orchestrator (`voice.output`, JAR-102). The file is read whole at start
//! ([`Config::into_parts`]).

use std::path::PathBuf;

use jarvis_protocol::{ModelProfileId, ProfileStore, SettingsStore, StoreError};
use parking_lot::Mutex;
use toml_edit::{DocumentMut, Item, Table};

use crate::StorageError;
use crate::config::{self, Config};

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
    fn record(&self, change: impl FnOnce(&mut DocumentMut)) -> Result<(), StoreError> {
        let _one_at_a_time = self.write.lock();
        let storage_error = |err: StorageError| StoreError::Write(err.to_string());
        Config::load(&self.path).map_err(storage_error)?;
        let text = config::read_text(&self.path)
            .map_err(storage_error)?
            .unwrap_or_default();
        let mut document: DocumentMut = text.parse().map_err(|err: toml_edit::TomlError| {
            StoreError::Write(format!("{}: {err}", self.path.display()))
        })?;
        change(&mut document);
        config::write_text(&self.path, &document.to_string()).map_err(storage_error)
    }
}

impl ProfileStore for ConfigStore {
    fn save_active(&self, profile: &ModelProfileId) -> Result<(), StoreError> {
        self.record(|document| {
            document.insert("activeProfile", toml_edit::value(profile.as_str()));
        })
    }
}

impl SettingsStore for ConfigStore {
    fn save_voice_output(&self, enabled: bool) -> Result<(), StoreError> {
        self.record(|document| {
            let settings = document
                .entry("settings")
                .or_insert_with(|| Item::Table(Table::new()));
            // `Config::load` accepted the file: `settings` is a table,
            // standard or inline.
            if let Some(settings) = settings.as_table_like_mut() {
                settings.insert("voiceOutput", toml_edit::value(enabled));
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_protocol::{CoreSettings, Lang, ModelProfile, ProfileKind};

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
    fn an_unreadable_file_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(&path, "activeProfile = [").unwrap();
        let store = ConfigStore::new(&path);
        assert!(matches!(
            store.save_active(&ModelProfileId::new("light")),
            Err(StoreError::Write(_))
        ));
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
    fn the_voice_output_of_an_unreadable_file_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(&path, "activeProfile = [").unwrap();
        let store = ConfigStore::new(&path);
        assert!(matches!(
            store.save_voice_output(false),
            Err(StoreError::Write(_))
        ));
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
