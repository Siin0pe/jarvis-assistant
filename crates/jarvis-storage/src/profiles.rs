//! [`ConfigProfiles`]: the model profiles of `config.toml` and the active
//! one, behind the protocol's [`ProfileStore`] port, for the core's
//! `ProfileManager` (JAR-43).

use std::path::PathBuf;

use jarvis_protocol::{ModelProfileId, ProfileStore, SavedProfiles, StoreError};
use parking_lot::Mutex;

use crate::StorageError;
use crate::config::Config;

/// The profiles of one `config.toml`.
///
/// Recording the active profile reads the file, changes `activeProfile` and
/// writes it back atomically. The records are made one at a time: Windows
/// refuses two renames over the same file at once, and two read-change-write
/// cycles at once would lose one change.
#[derive(Debug)]
pub struct ConfigProfiles {
    path: PathBuf,
    write: Mutex<()>,
}

impl ConfigProfiles {
    /// The profiles of the `config.toml` at `path`.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            write: Mutex::new(()),
        }
    }
}

impl ProfileStore for ConfigProfiles {
    fn load(&self) -> Result<SavedProfiles, StoreError> {
        let config = Config::load(&self.path).map_err(|err| StoreError::Read(err.to_string()))?;
        Ok(SavedProfiles {
            profiles: config.profiles,
            active: config.active_profile,
        })
    }

    fn save_active(&self, profile: &ModelProfileId) -> Result<(), StoreError> {
        let _one_at_a_time = self.write.lock();
        let write_error = |err: StorageError| StoreError::Write(err.to_string());
        let mut config = Config::load(&self.path).map_err(write_error)?;
        config.active_profile = Some(profile.clone());
        config.save(&self.path).map_err(write_error)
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
    fn loads_the_profiles_and_records_the_active_one() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let before = saved_config(&path);
        let store = ConfigProfiles::new(&path);

        let loaded = store.load().unwrap();
        assert_eq!(loaded.profiles, before.profiles);
        assert_eq!(loaded.active, None);

        store.save_active(&ModelProfileId::new("light")).unwrap();
        assert_eq!(
            store.load().unwrap().active,
            Some(ModelProfileId::new("light"))
        );
        // Everything else in the file is kept.
        let after = Config::load(&path).unwrap();
        assert_eq!(after.settings, before.settings);
        assert_eq!(after.profiles, before.profiles);
    }

    #[test]
    fn a_missing_file_has_no_profile() {
        let temp = tempfile::tempdir().unwrap();
        let store = ConfigProfiles::new(temp.path().join("config.toml"));
        assert_eq!(
            store.load().unwrap(),
            SavedProfiles {
                profiles: Vec::new(),
                active: None
            }
        );
    }

    #[test]
    fn an_unreadable_file_is_an_error() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        std::fs::write(&path, "activeProfile = [").unwrap();
        let store = ConfigProfiles::new(&path);
        assert!(matches!(store.load(), Err(StoreError::Read(_))));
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
        let store = ConfigProfiles::new(&path);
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
        assert!(store.load().unwrap().active.is_some());
    }
}
