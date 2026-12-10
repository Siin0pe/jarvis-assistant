//! `config.toml` (spec §6.6): the settings, the model profiles, the theme,
//! the onboarding journey and the plugins' choices.
//!
//! The file is parsed into its protocol type, so an unknown or mistyped key
//! is refused. `permissions.toml` is [`permissions`](crate::permissions)'s.
//! Writes go through `toml_file`: a temporary file with a unique name,
//! `sync_all`, then a rename, so a crash never leaves a half-written file.

use std::collections::BTreeMap;
use std::path::Path;

use jarvis_protocol::{
    CoreSettings, ModelProfile, ModelProfileId, OnboardingProgress, PluginId, SavedProfiles, Theme,
};
use serde::de::DeserializeOwned;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize};

use crate::error::{Result, StorageError};
use crate::toml_file;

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
    /// The GGUF file the user brought (`profile.add`, JAR-265), as an
    /// absolute path: the profile `custom` is built from it at start. Not
    /// one of `profiles`: the catalogue stays available beside it.
    #[serde(default)]
    pub custom_model: Option<String>,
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
        Ok(toml_file::read(path)?.unwrap_or_default())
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

fn write_toml<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let text = toml::to_string_pretty(value).map_err(|source| StorageError::TomlWrite {
        path: path.to_path_buf(),
        source,
    })?;
    toml_file::write_text(path, &text)
}

#[cfg(test)]
mod tests;
