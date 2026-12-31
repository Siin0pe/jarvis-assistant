//! `config.toml` (spec §6.6): the settings, the model profiles, the theme,
//! the onboarding journey, the plugins' choices and their settings' plain
//! values, and the connections the user added (ADR-0102).
//!
//! The file is parsed into its protocol type, so an unknown or mistyped key
//! is refused. `permissions.toml` is [`permissions`](crate::permissions)'s.
//! Writes go through `toml_file`: a temporary file with a unique name,
//! `sync_all`, then a rename, so a crash never leaves a half-written file.

use std::collections::BTreeMap;
use std::path::Path;

use jarvis_protocol::{
    Connection, ConnectionArgument, ConnectionCommand, ConnectionEnvName, ConnectionId,
    ConnectionInputError, ConnectionText, ConnectionUrl, CoreSettings, ModelProfile,
    ModelProfileId, ModelsFolder, OnboardingProgress, PluginId, PreviousModelsFolder,
    ProfileOrigin, SavedProfiles, SettingValue, Theme, validate_local,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Number, Value};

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
    /// The models folders previous moves left (`previousModelsFolder`,
    /// ADR-0128): one path or a list of absolute paths ending in `models`,
    /// without `..`; files identical in the current folder are deleted at
    /// the next start, and each cleaned folder is removed from the list. A
    /// single entry is written as text so older versions still read it.
    #[serde(
        default,
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "previous_models_folders",
        serialize_with = "serialize_previous_models_folders"
    )]
    pub previous_models_folder: Vec<PreviousModelsFolder>,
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

/// One connection of `[connections]`, its id the table's key. An online
/// connection keeps the file's shape it had before local connections
/// (ADR-0102, ADR-0181): `name`, `url` and, when known, `publisher`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum SavedConnection {
    /// A connection to an MCP server online.
    Online(SavedOnline),
    /// A local MCP server, its variables' values kept in the vault.
    Local(SavedLocal),
}

/// An online connection in `config.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedOnline {
    /// Its name.
    pub name: ConnectionText,
    /// The address of its MCP endpoint.
    pub url: ConnectionUrl,
    /// Who publishes the server, when known.
    #[serde(default)]
    pub publisher: Option<ConnectionText>,
}

/// A local connection in `config.toml`: its environment keeps names only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedLocal {
    /// Its name.
    pub name: ConnectionText,
    /// The program.
    pub command: ConnectionCommand,
    /// Its arguments.
    #[serde(default)]
    pub args: Vec<ConnectionArgument>,
    /// The names of its environment variables.
    #[serde(default)]
    pub env: Vec<ConnectionEnvName>,
}

impl<'de> Deserialize<'de> for SavedConnection {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Raw {
            Online(SavedOnline),
            Local(SavedLocal),
        }
        match Raw::deserialize(deserializer)? {
            Raw::Online(online) => Ok(Self::Online(online)),
            Raw::Local(local) => {
                validate_local(&local.command, &local.args, &local.env)
                    .map_err(serde::de::Error::custom)?;
                Ok(Self::Local(local))
            }
        }
    }
}

impl SavedConnection {
    /// The connection `id`.
    ///
    /// # Errors
    ///
    /// [`ConnectionInputError`] when a local connection's program and
    /// arguments do not fit together.
    pub fn into_connection(
        self,
        id: ConnectionId,
    ) -> std::result::Result<Connection, ConnectionInputError> {
        Ok(match self {
            Self::Online(SavedOnline {
                name,
                url,
                publisher,
            }) => Connection::Online {
                id,
                name,
                url,
                publisher,
            },
            Self::Local(SavedLocal {
                name,
                command,
                args,
                env,
            }) => Connection::local(id, name, command, args, env)?,
        })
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
        let Some(text) = toml_file::read_text(path)? else {
            return Ok(Self::default());
        };
        parse_config(path, &text)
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

/// Parses `previousModelsFolder`, accepting either a single string (written
/// when one folder waits, for compatibility with older versions) or a list
/// of strings (when several moves ran before a cleanup succeeded).
fn previous_models_folders<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Vec<PreviousModelsFolder>, D::Error> {
    struct Folders;

    impl<'de> serde::de::Visitor<'de> for Folders {
        type Value = Vec<PreviousModelsFolder>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a previous models folder path or a list of paths")
        }

        fn visit_str<E: serde::de::Error>(
            self,
            value: &str,
        ) -> std::result::Result<Self::Value, E> {
            PreviousModelsFolder::parse(value)
                .map(|folder| vec![folder])
                .map_err(E::custom)
        }

        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> std::result::Result<Self::Value, A::Error> {
            let mut folders = Vec::new();
            while let Some(folder) = seq.next_element::<PreviousModelsFolder>()? {
                folders.push(folder);
            }
            Ok(folders)
        }
    }

    deserializer.deserialize_any(Folders)
}

/// Writes a single pending folder as text so older versions still start;
/// writes two or more as a list.
fn serialize_previous_models_folders<S: serde::Serializer>(
    folders: &[PreviousModelsFolder],
    serializer: S,
) -> std::result::Result<S::Ok, S::Error> {
    match folders {
        [only] => only.serialize(serializer),
        many => many.serialize(serializer),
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
/// field on the wire. Merged as JSON: a default of `None` is a `null` there,
/// and TOML has no way to write it.
fn with_defaults<E: serde::de::Error, T: Default + Serialize + DeserializeOwned>(
    saved: toml::Table,
) -> std::result::Result<T, E> {
    let defaults = serde_json::to_value(T::default()).map_err(E::custom)?;
    let saved = saved
        .into_iter()
        .map(|(key, value)| match json(value) {
            Ok(value) => Ok((key, value)),
            // The prefix is how `TomlErrorKind` tells it from a syntax error.
            Err(refused) => Err(E::custom(format_args!(
                "invalid value: {refused} in `{key}`"
            ))),
        })
        .collect::<std::result::Result<Vec<_>, E>>()?;
    let read = |entries: &[(String, Value)]| {
        let mut merged = defaults.clone();
        for (key, value) in entries {
            overlay(&mut merged, key, value.clone());
        }
        serde_json::from_value::<T>(merged)
    };
    read(&saved).map_err(|error| {
        // serde_json's error does not say which key holds the value.
        match saved
            .iter()
            .find(|entry| read(std::slice::from_ref(*entry)).is_err())
        {
            Some((key, _)) => E::custom(format_args!("{error} in `{key}`")),
            None => E::custom(error),
        }
    })
}

/// A value of the file as JSON. One JSON cannot hold is refused: `nan` would
/// otherwise read as `null`, a setting left unset.
fn json(value: toml::Value) -> std::result::Result<Value, String> {
    Ok(match value {
        toml::Value::String(text) => Value::String(text),
        toml::Value::Integer(number) => Value::from(number),
        toml::Value::Float(number) => Value::Number(
            Number::from_f64(number).ok_or_else(|| format!("{number} is not a value"))?,
        ),
        toml::Value::Boolean(flag) => Value::Bool(flag),
        toml::Value::Datetime(date) => {
            return Err(format!("{date} is not a value"));
        }
        toml::Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(json)
                .collect::<std::result::Result<_, _>>()?,
        ),
        toml::Value::Table(table) => Value::Object(
            table
                .into_iter()
                .map(|(key, value)| Ok::<_, String>((key, json(value)?)))
                .collect::<std::result::Result<_, _>>()?,
        ),
    })
}

/// Parses a table of the file over its defaults (see [`with_defaults`]).
fn table_with_defaults<'de, D: Deserializer<'de>, T: Default + Serialize + DeserializeOwned>(
    deserializer: D,
) -> std::result::Result<T, D::Error> {
    with_defaults(toml::Table::deserialize(deserializer)?)
}

/// Puts `saved` over the default at `key`, table by table: a nested table
/// the file holds in part (`[settings.shortcuts]` with `wake` only) keeps
/// the defaults of the keys it leaves out.
fn overlay(defaults: &mut Value, key: &str, saved: Value) {
    let Value::Object(defaults) = defaults else {
        return;
    };
    match (defaults.get_mut(key), saved) {
        (Some(nested @ Value::Object(_)), Value::Object(saved)) => {
            for (key, value) in saved {
                overlay(nested, &key, value);
            }
        }
        (_, saved) => {
            defaults.insert(key.to_owned(), saved);
        }
    }
}

/// Reads a `config.toml` text, moving the old `settings.display.hideUpcoming`
/// switch to the sources it hid: the next reminder, and every recorded
/// connection's line. Every other key is read as it is.
pub(crate) fn parse_config(path: &Path, text: &str) -> Result<Config> {
    let mut table: toml::Table =
        toml::from_str(text).map_err(|source| StorageError::toml_read(path, text, source))?;
    if migrate_legacy_display(&mut table) {
        let migrated = toml::to_string(&table).map_err(|source| StorageError::TomlWrite {
            path: path.to_path_buf(),
            source,
        })?;
        toml::from_str(&migrated).map_err(|source| StorageError::toml_read(path, text, source))
    } else {
        toml::from_str(text).map_err(|source| StorageError::toml_read(path, text, source))
    }
}

/// Moves `[settings.display] hideUpcoming` to `hiddenHomeLines` when it is
/// there; `true` when the table changed.
fn migrate_legacy_display(table: &mut toml::Table) -> bool {
    let connections: Vec<String> = table
        .get("connections")
        .and_then(toml::Value::as_table)
        .map(|connections| connections.keys().cloned().collect())
        .unwrap_or_default();
    let Some(display) = table
        .get_mut("settings")
        .and_then(toml::Value::as_table_mut)
        .and_then(|settings| settings.get_mut("display"))
        .and_then(toml::Value::as_table_mut)
    else {
        return false;
    };
    let legacy = match display.remove("hideUpcoming") {
        Some(toml::Value::Boolean(flag)) => flag,
        Some(other) => {
            display.insert("hideUpcoming".to_owned(), other);
            return false;
        }
        None => return false,
    };
    if legacy {
        let mut hidden: Vec<String> = display
            .get("hiddenHomeLines")
            .and_then(toml::Value::as_array)
            .map(|lines| {
                lines
                    .iter()
                    .filter_map(|value| value.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        hidden.push("jarvis.reminders".to_owned());
        hidden.extend(connections.into_iter().map(|id| format!("mcp:{id}")));
        hidden.sort();
        hidden.dedup();
        display.insert(
            "hiddenHomeLines".to_owned(),
            toml::Value::Array(hidden.into_iter().map(toml::Value::String).collect()),
        );
    }
    true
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
