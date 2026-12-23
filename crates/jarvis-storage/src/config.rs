//! `config.toml` (spec §6.6): the settings, the model profiles, the theme,
//! the onboarding journey, the plugins' choices and their settings' plain
//! values, and the connections the user added (ADR-0102).
//!
//! The file is parsed into its protocol type, so an unknown or mistyped key
//! is refused. `permissions.toml` is [`permissions`](crate::permissions)'s.
//! Writes go through `toml_file`: a temporary file with a unique name,
//! `sync_all`, then a rename, so a crash never leaves a half-written file.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use jarvis_protocol::{
    Connection, ConnectionId, ConnectionText, ConnectionUrl, CoreSettings, ModelProfile,
    ModelProfileId, OnboardingProgress, PluginId, ProfileOrigin, SavedProfiles, SettingValue,
    Theme,
};
use serde::de::DeserializeOwned;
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
    /// saved by an older Jarvis stays readable, and a key of
    /// `UNUSED_SETTINGS` is dropped.
    #[serde(default, deserialize_with = "settings")]
    pub settings: CoreSettings,
    /// Model profiles (EF-12). Accepts both the current `origin` table and
    /// the legacy beta keys (`kind`, `modelId`, `mmprojId`, `modelPath`).
    #[serde(default, deserialize_with = "profiles")]
    pub profiles: Vec<ModelProfile>,
    /// The HUD's theme (`theme.select`); the Jarvis colors, dark,
    /// when missing, and a key the table lacks takes its default.
    #[serde(default, deserialize_with = "table_with_defaults")]
    pub theme: Theme,
    /// The user answered whether Jarvis starts with the computer
    /// (`autostart.set`): they are not asked again. Not whether it
    /// does, which the system alone says.
    #[serde(default)]
    pub autostart_asked: bool,
    /// Where the first-launch journey stands (ADR-0072).
    #[serde(default)]
    pub onboarding: Option<OnboardingProgress>,
    /// The GGUF file the user brought (`profile.add`), as an
    /// absolute path: the profile `custom` is built from it at start. Not
    /// one of `profiles`: the catalogue stays available beside it.
    #[serde(default)]
    pub custom_model: Option<String>,
    /// Where the models live when the user moved them (`modelsFolder`,
    /// ADR-0128): an absolute path ending in `Jarvis/models`; a missing key
    /// keeps `<data>/models/`.
    #[serde(default)]
    pub models_folder: Option<ModelsFolder>,
    /// The plugins the user turned on or off (`plugin.enable`,
    /// `plugin.disable`, EF-10), by id; one left out takes its manifest's
    /// `defaultEnabled`.
    #[serde(default)]
    pub plugins: BTreeMap<PluginId, bool>,
    /// The values of the plugins' own settings (`plugin.configure`), by
    /// plugin and key, as `[pluginSettings."jarvis.websearch"]`. Never a
    /// secret: those are in the system credential store.
    #[serde(default)]
    pub plugin_settings: BTreeMap<PluginId, BTreeMap<String, SettingValue>>,
    /// The connections to MCP servers online the user added
    /// (`connection.add`), by id, as `[connections."<id>"]`. Never a token:
    /// those are in the system credential store.
    #[serde(default)]
    pub connections: BTreeMap<ConnectionId, SavedConnection>,
}

/// A models folder the user chose (`modelsFolder`, ADR-0128): an absolute
/// path ending in `Jarvis/models`, `<chosen>/Jarvis/models`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelsFolder(PathBuf);

impl ModelsFolder {
    /// Reads `text` as a models folder: an absolute path ending in
    /// `Jarvis/models`, with no `..`.
    ///
    /// # Errors
    ///
    /// An `invalid value` message naming the rule `text` breaks.
    pub fn parse(text: &str) -> std::result::Result<Self, &'static str> {
        let path = PathBuf::from(text);
        if !path.is_absolute() {
            return Err("invalid value: modelsFolder must be an absolute path");
        }
        if path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
        {
            return Err("invalid value: modelsFolder must not contain `..`");
        }
        let mut parts = path.components().rev();
        let ends = matches!(
            (parts.next(), parts.next()),
            (Some(Component::Normal(models)), Some(Component::Normal(jarvis)))
                if models.to_string_lossy().eq_ignore_ascii_case("models")
                    && jarvis.to_string_lossy().eq_ignore_ascii_case("jarvis")
        );
        if !ends {
            return Err("invalid value: modelsFolder must end in Jarvis/models");
        }
        Ok(Self(path))
    }

    /// The path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// The path as text with this system's separator, as the Windows
    /// uninstaller reads it (`\` on Windows).
    #[must_use]
    pub fn text(&self) -> String {
        let mut text = String::new();
        for part in self.0.components() {
            match part {
                Component::Prefix(prefix) => {
                    text.push_str(&prefix.as_os_str().to_string_lossy());
                }
                Component::RootDir => {
                    if !text.ends_with(std::path::MAIN_SEPARATOR) {
                        text.push(std::path::MAIN_SEPARATOR);
                    }
                }
                Component::Normal(name) => {
                    if !text.is_empty() && !text.ends_with(std::path::MAIN_SEPARATOR) {
                        text.push(std::path::MAIN_SEPARATOR);
                    }
                    text.push_str(&name.to_string_lossy());
                }
                Component::CurDir | Component::ParentDir => {}
            }
        }
        text
    }
}

impl Serialize for ModelsFolder {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text())
    }
}

impl<'de> Deserialize<'de> for ModelsFolder {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).map_err(<D::Error as serde::de::Error>::custom)
    }
}

/// One connection of `[connections]`, its id the table's key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedConnection {
    /// Its name.
    pub name: ConnectionText,
    /// The address of its MCP endpoint.
    pub url: ConnectionUrl,
    /// Who publishes the server, when known.
    #[serde(default)]
    pub publisher: Option<ConnectionText>,
}

impl SavedConnection {
    /// The connection `id`.
    #[must_use]
    pub fn into_connection(self, id: ConnectionId) -> Connection {
        Connection {
            id,
            name: self.name,
            url: self.url,
            publisher: self.publisher,
        }
    }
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

/// Parses `[[profiles]]`, accepting both the current `origin` table and the
/// legacy beta keys (`kind`, `modelId`, `mmprojId`, `modelPath`): `kind` is
/// ignored, `modelPath` gives [`ProfileOrigin::Brought`], `modelId` gives
/// [`ProfileOrigin::Catalogue`], and anything else gives
/// [`ProfileOrigin::Manual`]. Unknown keys and contradictory combinations
/// (`modelPath` alongside `modelId`/`mmprojId`, `mmprojId` without `modelId`,
/// or `origin` alongside legacy keys) are refused.
fn profiles<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Vec<ModelProfile>, D::Error> {
    let tables = Vec::<toml::Table>::deserialize(deserializer)?;
    tables.into_iter().map(parse_profile).collect()
}

fn parse_profile<E: serde::de::Error>(
    mut table: toml::Table,
) -> std::result::Result<ModelProfile, E> {
    if !table.contains_key("origin") {
        let _ignored_kind = table.remove("kind");
        let model_id = optional_string("modelId", table.remove("modelId"))?;
        let mmproj_id = optional_string("mmprojId", table.remove("mmprojId"))?;
        let model_path = optional_string("modelPath", table.remove("modelPath"))?;
        let origin = match (model_id, mmproj_id, model_path) {
            (Some(_), _, Some(_)) | (_, Some(_), Some(_)) => {
                return Err(E::custom(
                    "a profile cannot set both modelPath and modelId or mmprojId",
                ));
            }
            (None, Some(_), None) => return Err(E::custom("mmprojId requires modelId")),
            (None, None, Some(model_path)) => ProfileOrigin::Brought { model_path },
            (Some(model_id), mmproj_id, None) => ProfileOrigin::Catalogue {
                model_id,
                mmproj_id,
            },
            (None, None, None) => ProfileOrigin::Manual,
        };
        let encoded = toml::Value::try_from(origin).map_err(E::custom)?;
        table.insert("origin".to_owned(), encoded);
    }
    table.try_into().map_err(E::custom)
}

fn optional_string<E: serde::de::Error>(
    key: &str,
    value: Option<toml::Value>,
) -> std::result::Result<Option<String>, E> {
    match value {
        None => Ok(None),
        Some(toml::Value::String(text)) => Ok(Some(text)),
        Some(_) => Err(E::custom(format!("{key} must be a string"))),
    }
}

/// Keys of `[settings]` that no setting reads: dropped when the file is
/// read, so a file that holds one loads. `wakeThreshold` is a wake word
/// sensitivity: the name is read in the transcript, with no threshold
/// (ADR-0080).
const UNUSED_SETTINGS: &[&str] = &["wakeThreshold"];

/// Parses `[settings]` over its defaults, without its `UNUSED_SETTINGS`.
fn settings<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<CoreSettings, D::Error> {
    let mut saved = toml::Table::deserialize(deserializer)?;
    for key in UNUSED_SETTINGS {
        saved.remove(*key);
    }
    with_defaults(saved)
}

/// Parses a table of the file (`settings`, `theme`) over its defaults: a
/// key the file lacks takes its default, a present value is kept, and an
/// unknown key is still refused by the protocol type, which requires every
/// field on the wire.
fn with_defaults<E: serde::de::Error, T: Default + Serialize + DeserializeOwned>(
    saved: toml::Table,
) -> std::result::Result<T, E> {
    let mut table = toml::Table::try_from(T::default()).map_err(E::custom)?;
    overlay(&mut table, saved);
    table.try_into().map_err(E::custom)
}

/// Parses a table of the file over its defaults (see [`with_defaults`]).
fn table_with_defaults<'de, D: Deserializer<'de>, T: Default + Serialize + DeserializeOwned>(
    deserializer: D,
) -> std::result::Result<T, D::Error> {
    with_defaults(toml::Table::deserialize(deserializer)?)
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
