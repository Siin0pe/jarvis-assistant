//! TOML files: `config.toml` and `permissions.toml` (spec §6.6).
//!
//! Each file is parsed into its protocol type, so an unknown or mistyped key
//! is refused. Writes go through a temporary file and a rename, so a crash
//! never leaves a half-written file.

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

use tempfile::NamedTempFile;

use jarvis_protocol::{
    CoreSettings, ModelProfile, ModelProfileId, OnboardingProgress, PermissionSettings, PluginId,
    SavedProfiles, Theme,
};
use serde::de::DeserializeOwned;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::{Result, StorageError};

pub(crate) mod edit;

/// Content of `config.toml`. Every key is `camelCase`, as in the protocol
/// types the file is parsed into ([`CoreSettings`], [`ModelProfile`]).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Config {
    /// The profile in use (`profile.select`); `None` uses the first one.
    #[serde(default)]
    pub active_profile: Option<ModelProfileId>,
    /// Settings of Jarvis itself; a missing key takes its default, so a file
    /// saved by an older Jarvis stays readable.
    #[serde(default, deserialize_with = "with_defaults")]
    pub settings: CoreSettings,
    /// Model profiles (EF-12).
    #[serde(default)]
    pub profiles: Vec<ModelProfile>,
    /// The HUD's theme (`theme.select`, JAR-149); the Jarvis colors, dark,
    /// when missing, and a key the table lacks takes its default.
    #[serde(default, deserialize_with = "with_defaults")]
    pub theme: Theme,
    /// The user answered whether Jarvis starts with the computer
    /// (`autostart.set`, JAR-189): they are not asked again. Not whether it
    /// does, which the system alone says.
    #[serde(default)]
    pub autostart_asked: bool,
    /// Where the first-launch journey stands (JAR-261, ADR-0072).
    #[serde(default)]
    pub onboarding: Option<OnboardingProgress>,
    /// The plugins the user turned on or off (`plugin.enable`,
    /// `plugin.disable`, EF-10), by id; one left out takes its manifest's
    /// `defaultEnabled`.
    #[serde(default)]
    pub plugins: BTreeMap<PluginId, bool>,
}

impl Config {
    /// Reads `path`; a missing file gives the default configuration.
    ///
    /// # Errors
    ///
    /// [`StorageError::Io`] when the file cannot be read, and
    /// [`StorageError::TomlRead`] when it does not match [`Config`].
    pub fn load(path: &Path) -> Result<Self> {
        Ok(read_toml(path)?.unwrap_or_default())
    }

    /// The settings, and the model profiles with the active one for the
    /// core's `ProfileManager`: the file is read once at start (ADR-0022).
    #[must_use]
    pub fn into_parts(self) -> (CoreSettings, SavedProfiles) {
        let profiles = SavedProfiles {
            profiles: self.profiles,
            active: self.active_profile,
        };
        (self.settings, profiles)
    }

    /// Writes the configuration to `path`, replacing it atomically.
    ///
    /// # Errors
    ///
    /// [`StorageError::TomlWrite`] or [`StorageError::Io`].
    pub fn save(&self, path: &Path) -> Result<()> {
        write_toml(path, self)
    }
}

/// Parses a table of the file (`settings`, `theme`) over its defaults: a
/// key the file lacks takes its default, a present value is kept, and an
/// unknown key is still refused by the protocol type, which requires every
/// field on the wire.
fn with_defaults<'de, D: Deserializer<'de>, T: Default + Serialize + DeserializeOwned>(
    deserializer: D,
) -> std::result::Result<T, D::Error> {
    let saved = toml::Table::deserialize(deserializer)?;
    let mut table = toml::Table::try_from(T::default()).map_err(D::Error::custom)?;
    overlay(&mut table, saved);
    table.try_into().map_err(D::Error::custom)
}

/// Puts each key of `saved` over `defaults`, table by table: a nested
/// table the file holds in part (`[settings.shortcuts]` with `wake` only)
/// keeps the defaults of the keys it leaves out.
fn overlay(defaults: &mut toml::Table, saved: toml::Table) {
    for (key, value) in saved {
        match (defaults.get_mut(&key), value) {
            (Some(toml::Value::Table(defaults)), toml::Value::Table(saved)) => {
                overlay(defaults, saved);
            }
            (_, value) => {
                defaults.insert(key, value);
            }
        }
    }
}

/// Reads `permissions.toml`; `None` when the file does not exist yet, so the
/// permission gate applies its defaults (JAR-8).
///
/// # Errors
///
/// [`StorageError::Io`] when the file cannot be read, and
/// [`StorageError::TomlRead`] when it does not match [`PermissionSettings`].
pub fn load_permissions(path: &Path) -> Result<Option<PermissionSettings>> {
    read_text(path)?
        .map(|text| parse_permissions(path, &text))
        .transpose()
}

/// Parses `text`, the content of `permissions.toml` at `path`. A file saved
/// before JAR-122 has no `forbiddenFolders`: it reads as empty. Any other
/// missing key, or an unknown one, is still an error (`PermissionSettings`
/// requires every field on the wire).
pub(crate) fn parse_permissions(path: &Path, text: &str) -> Result<PermissionSettings> {
    let mut table: toml::Table = parse_toml(path, text)?;
    table
        .entry("forbiddenFolders")
        .or_insert_with(|| toml::Value::Array(Vec::new()));
    table
        .try_into()
        .map_err(|source| StorageError::toml_read(path, text, source))
}

fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    read_text(path)?
        .map(|text| parse_toml(path, &text))
        .transpose()
}

/// Parses `text`, the content of `path`.
pub(crate) fn parse_toml<T: DeserializeOwned>(path: &Path, text: &str) -> Result<T> {
    toml::from_str(text).map_err(|source| StorageError::toml_read(path, text, source))
}

/// The text of `path`; `None` when the file does not exist.
pub(crate) fn read_text(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(StorageError::io(path, source)),
    }
}

/// Replaces `path` with `text`, atomically (see [`write_atomic`]).
pub(crate) fn write_text(path: &Path, text: &str) -> Result<()> {
    write_atomic(path, text.as_bytes()).map_err(|source| StorageError::io(path, source))
}

fn write_toml<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let text = toml::to_string_pretty(value).map_err(|source| StorageError::TomlWrite {
        path: path.to_path_buf(),
        source,
    })?;
    write_text(path, &text)
}

/// Replaces `path` with `bytes`, atomically.
///
/// The bytes go to a temporary file with a unique name next to `path` (a
/// rename stays on one volume), flushed to the disk with `sync_all` so the
/// rename never exposes an empty or truncated file after a power loss, then
/// renamed over `path` (`persist`: `MoveFileExW` with
/// `MOVEFILE_REPLACE_EXISTING` on Windows). A temporary file that is not
/// persisted is deleted.
///
/// No test covers the power loss: it cannot be simulated in a unit test,
/// and the tools that test crash safety only run on Linux. The rename
/// itself is not written through, so a power loss right after a save can
/// bring back the previous file, complete.
fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let folder = match path.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    let mut file = NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|err| err.error)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use jarvis_protocol::{Appearance, Lang, ProfileKind, Shortcuts};

    fn profile() -> ModelProfile {
        ModelProfile {
            name: ModelProfileId::new("local"),
            kind: ProfileKind::Standard,
            base_url: "http://127.0.0.1:8080".into(),
            model: "model.gguf".into(),
            mmproj: None,
            model_id: None,
            mmproj_id: None,
            ctx_size: 32_768,
            local: true,
        }
    }

    #[test]
    fn missing_config_gives_defaults() {
        let temp = tempfile::tempdir().unwrap();
        let config = Config::load(&temp.path().join("config.toml")).unwrap();
        assert_eq!(config, Config::default());
    }

    #[test]
    fn splits_into_the_settings_and_the_saved_profiles() {
        let settings = CoreSettings {
            thinking: true,
            ..CoreSettings::default()
        };
        let config = Config {
            active_profile: Some(ModelProfileId::new("local")),
            settings: settings.clone(),
            profiles: vec![profile()],
            theme: Theme::default(),
            autostart_asked: false,
            onboarding: None,
            plugins: std::collections::BTreeMap::new(),
        };
        assert_eq!(
            config.into_parts(),
            (
                settings,
                SavedProfiles {
                    profiles: vec![profile()],
                    active: Some(ModelProfileId::new("local")),
                }
            )
        );
        // A missing file: no profile, none chosen.
        assert_eq!(
            Config::default().into_parts().1,
            SavedProfiles {
                profiles: Vec::new(),
                active: None,
            }
        );
    }

    #[test]
    fn config_round_trips() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let config = Config {
            active_profile: Some(ModelProfileId::new("local")),
            settings: CoreSettings::default(),
            profiles: vec![profile()],
            theme: Theme {
                plugin_id: None,
                appearance: Appearance::Light,
            },
            autostart_asked: true,
            onboarding: None,
            plugins: std::collections::BTreeMap::new(),
        };
        config.save(&path).unwrap();
        assert_eq!(Config::load(&path).unwrap(), config);

        // One key style in the whole file: camelCase.
        let text = fs::read_to_string(&path).unwrap();
        for key in ["activeProfile", "idleTimeoutMs", "baseUrl", "ctxSize"] {
            assert!(
                text.contains(key),
                "{key} missing in:
{text}"
            );
        }
        for key in ["active_profile", "base_url", "ctx_size"] {
            assert!(
                !text.contains(key),
                "{key} found in:
{text}"
            );
        }
        let names: Vec<_> = fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["config.toml"], "temporary file left behind");
    }

    #[test]
    fn concurrent_saves_never_corrupt_the_file() {
        // Each save has its own temporary file: two saves at once never
        // write into the same one, so the file is always one save, whole.
        // Windows may refuse a rename while another one replaces the same
        // file (access denied): the owner of the file serializes its saves.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        let profiles: Vec<_> = (0..8)
            .map(|writer| Some(ModelProfileId::new(format!("p{writer}"))))
            .collect();
        std::thread::scope(|scope| {
            for profile in &profiles {
                let path = &path;
                scope.spawn(move || {
                    let config = Config {
                        active_profile: profile.clone(),
                        ..Config::default()
                    };
                    for _ in 0..25 {
                        match config.save(path) {
                            Ok(()) => {}
                            Err(StorageError::Io { source, .. })
                                if source.kind() == io::ErrorKind::PermissionDenied => {}
                            Err(err) => panic!("{err}"),
                        }
                    }
                });
            }
        });
        let saved = Config::load(&path).unwrap();
        assert!(profiles.contains(&saved.active_profile), "{saved:?}");
        let names: Vec<_> = fs::read_dir(temp.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["config.toml"], "temporary file left behind");
    }

    #[test]
    fn reads_a_config_saved_before_the_split_delays() {
        // A file saved before JAR-105: no `autoPauseMs` nor `voiceOutput`.
        // A missing key takes its default; a present one is kept as is.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(
            &path,
            r#"
[settings]
revision = 3
language = "fr"
idleTimeoutMs = 8000
followUpMs = 6000
wakeThreshold = 35
thinking = true
autoUpdateCheck = true
reducedMotion = false

[settings.voices]
"#,
        )
        .unwrap();
        let settings = Config::load(&path).unwrap().settings;
        assert_eq!(
            settings,
            CoreSettings {
                revision: 3,
                follow_up_ms: 6_000,
                wake_threshold: 35, // saved: kept, whatever the default
                thinking: true,
                ..CoreSettings::default()
            }
        );
    }

    #[test]
    fn reads_a_config_saved_before_echo_cancellation() {
        // A file saved before JAR-103 has no `echoCancellation`: it is on.
        // One that turns it off keeps it off.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(
            &path,
            "[settings]\nlanguage = \"en\"\nvoiceOutput = false\n",
        )
        .unwrap();
        let settings = Config::load(&path).unwrap().settings;
        assert!(settings.echo_cancellation);
        assert!(!settings.voice_output);

        fs::write(&path, "[settings]\nechoCancellation = false\n").unwrap();
        assert!(!Config::load(&path).unwrap().settings.echo_cancellation);
    }

    #[test]
    fn reads_a_config_saved_before_the_wake_word_switch() {
        // A file saved before JAR-151 has no `wakeWord`: the name wakes
        // Jarvis. One that turns it off keeps it off.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(&path, "[settings]\nwakeThreshold = 35\n").unwrap();
        assert!(Config::load(&path).unwrap().settings.wake_word);

        fs::write(&path, "[settings]\nwakeWord = false\n").unwrap();
        assert!(!Config::load(&path).unwrap().settings.wake_word);
    }

    #[test]
    fn reads_a_config_saved_before_the_memory_switch() {
        // A file saved before JAR-10 has no `memory`: Jarvis remembers.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(&path, "[settings]\nlanguage = \"en\"\n").unwrap();
        assert!(Config::load(&path).unwrap().settings.memory);
        fs::write(&path, "[settings]\nmemory = false\n").unwrap();
        assert!(!Config::load(&path).unwrap().settings.memory);
    }

    #[test]
    fn reads_a_config_saved_before_the_shortcuts() {
        // A file saved before JAR-109 has no `shortcuts`; one edited by
        // hand may hold some of them only.
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(&path, "[settings]\nlanguage = \"en\"\n").unwrap();
        let settings = Config::load(&path).unwrap().settings;
        assert_eq!(settings.shortcuts, Shortcuts::default());
        assert_eq!(settings.language, Lang::En);

        fs::write(&path, "[settings.shortcuts]\nwake = \"Alt+Space\"\n").unwrap();
        assert_eq!(
            Config::load(&path).unwrap().settings.shortcuts,
            Shortcuts {
                wake: "Alt+Space".into(),
                ..Shortcuts::default()
            }
        );

        // An unknown shortcut is still refused.
        fs::write(&path, "[settings.shortcuts]\nmute = \"Alt+KeyM\"\n").unwrap();
        assert!(matches!(
            Config::load(&path),
            Err(StorageError::TomlRead { .. })
        ));
    }

    #[test]
    fn unknown_settings_key_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(&path, "[settings]\nwakeWord = \"Friday\"\n").unwrap();
        assert!(matches!(
            Config::load(&path),
            Err(StorageError::TomlRead { .. })
        ));
    }

    #[test]
    fn unknown_key_is_refused() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("config.toml");
        fs::write(&path, "unknown_key = 1\n").unwrap();
        assert!(matches!(
            Config::load(&path),
            Err(StorageError::TomlRead { .. })
        ));
    }

    #[test]
    fn a_permissions_file_without_forbidden_folders_reads_as_empty() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("permissions.toml");
        fs::write(
            &path,
            "revision = 1\nvalidation = \"sensitive\"\nrules = []\nprotectedFolders = []\n",
        )
        .unwrap();
        let settings = load_permissions(&path).unwrap().unwrap();
        assert_eq!(settings.forbidden_folders, Vec::<String>::new());
        // Another missing key is still an error.
        fs::write(&path, "revision = 1\nrules = []\nprotectedFolders = []\n").unwrap();
        assert!(load_permissions(&path).is_err());
    }

    #[test]
    fn a_missing_permissions_file_is_none() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("permissions.toml");
        assert_eq!(load_permissions(&path).unwrap(), None);
    }
}
