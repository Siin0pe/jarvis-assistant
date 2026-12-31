//! [`ConfigStore`]: records the changes made while Jarvis runs in
//! `config.toml`: the active model profile, behind the protocol's
//! [`ProfileStore`] port, for the core's `ProfileManager`, and the
//! settings changed by a command, behind [`SettingsStore`], for the
//! orchestrator (`voice.output`, `settings.update` and
//! `theme.select`) and the shell (`shortcut.set`); and the
//! plugins turned on or off and their settings, behind [`PluginStore`],
//! for the plugin host: the plain values in the file, the secrets in the
//! system credential store ([`Secrets`]).
//! The file is read whole at start ([`Config::into_parts`]).

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use jarvis_protocol::{
    CoreSettings, ModelProfileId, ModelsFolder, ModelsPath, OnboardingProgress, PluginId,
    PluginStore, PreviousModelsFolder, ProfileStore, RecordedSettings, SecretValues, SettingDecl,
    SettingValue, SettingsStore, ShortcutAction, StoreError, Theme,
};
use parking_lot::Mutex;
use serde::Serialize;
use toml_edit::{DocumentMut, Item};

use crate::StorageError;
use crate::config::edit::table_in;
use crate::config::{Config, edit};
use crate::secrets::Secrets;
use crate::toml_file;

mod connections;
mod plugin_settings;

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
    /// Where the plugins' secrets go; `None` when the system has no
    /// credential store, and then a secret is neither read nor recorded.
    secrets: Option<Secrets>,
}

impl ConfigStore {
    /// Records in the `config.toml` at `path`, with no credential store.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            write: Mutex::new(()),
            secrets: None,
        }
    }

    /// Keeps the plugins' secrets in `secrets`.
    #[must_use]
    pub fn with_secrets(mut self, secrets: Secrets) -> Self {
        self.secrets = Some(secrets);
        self
    }

    /// Reads the file, applies `change` to its document and writes it back
    /// atomically, one record at a time. A file Jarvis could not start from
    /// is refused, never overwritten.
    fn record(&self, change: impl FnOnce(&mut DocumentMut, &Config)) -> Result<(), StoreError> {
        let _one_at_a_time = self.write.lock();
        let storage_error = |err: StorageError| StoreError::Write(err.to_string());
        // Read once: the text checked is the text edited.
        let text = toml_file::read_text(&self.path)
            .map_err(storage_error)?
            .unwrap_or_default();
        let config = crate::config::parse_config(&self.path, &text).map_err(storage_error)?;
        let mut document: DocumentMut = text.parse().map_err(|err: toml_edit::TomlError| {
            StoreError::Write(format!("{}: {err}", self.path.display()))
        })?;
        change(&mut document, &config);
        toml_file::write_text(&self.path, &document.to_string()).map_err(storage_error)
    }
}

/// `custom` rewritten under `destination` when it sits inside `previous`:
/// the path of the same file relative to the old models folder. Resolves
/// symlinks on `custom` and walks its ancestors by system identity
/// (`same-file`) first so a path through a link, share or mount still
/// matches without falsely rewriting a link that points outside `previous`,
/// falling back to canonical caseless names when the file or folder is
/// absent.
fn rewritten_custom_model(
    previous: &PreviousModelsFolder,
    custom: &str,
    destination: &ModelsPath,
) -> Option<String> {
    let custom = Path::new(custom);
    if !custom.is_absolute() {
        return None;
    }
    let suffix = if let Ok(resolved) = std::fs::canonicalize(custom) {
        relative_inside_by_identity(previous.path(), &resolved)
    } else {
        relative_inside_by_identity(previous.path(), custom)
            .or_else(|| relative_inside_by_names(previous.path(), custom))
    }?;
    if suffix.as_os_str().is_empty()
        || suffix
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return None;
    }
    let rewritten = destination.path().join(suffix);
    Some(rewritten.to_string_lossy().into_owned())
}

fn relative_inside_by_identity(previous: &Path, custom: &Path) -> Option<PathBuf> {
    let ancestor = custom
        .ancestors()
        .skip(1)
        .find(|above| same_file::is_same_file(above, previous).unwrap_or(false))?;
    custom.strip_prefix(ancestor).ok().map(Path::to_path_buf)
}

fn relative_inside_by_names(previous: &Path, custom: &Path) -> Option<PathBuf> {
    let folder = names(previous);
    let path = names(custom);
    if path.len() <= folder.len() || !path.starts_with(&folder) {
        return None;
    }
    Some(custom.components().skip(folder.len()).collect())
}

/// Whether two folder paths lead to the same directory: by system identity
/// (`same-file`), or by their canonical-caseless names when a folder is
/// absent.
fn same_folder(a: &Path, b: &Path) -> bool {
    same_file::is_same_file(a, b).unwrap_or(false) || names(a) == names(b)
}

/// Writes `pending` to `previousModelsFolder`: absent when empty, a single
/// string when one folder waits (so older versions still read the file), or
/// an array when several wait.
fn write_previous_models_folders(
    table: &mut dyn toml_edit::TableLike,
    pending: &[PreviousModelsFolder],
) {
    match pending {
        [] => {
            table.remove("previousModelsFolder");
        }
        [only] => {
            edit::set_value(
                table,
                "previousModelsFolder",
                toml_edit::Value::from(only.text()),
            );
        }
        many => {
            let array: toml_edit::Array = many
                .iter()
                .map(|item| toml_edit::Value::from(item.text()))
                .collect();
            edit::set_value(
                table,
                "previousModelsFolder",
                toml_edit::Value::Array(array),
            );
        }
    }
}

/// Each component of `path`, folded by the Unicode canonical caseless
/// match, as the permission gate compares paths (ADR-0028, ADR-0128).
fn names(path: &Path) -> Vec<String> {
    path.components()
        .map(|part| fold(&part.as_os_str().to_string_lossy()))
        .collect()
}

/// `name` in the form the canonical caseless match compares:
/// `NFD(casefold(NFD(name)))`.
fn fold(name: &str) -> String {
    use unicode_normalization::UnicodeNormalization;

    name.nfd()
        .collect::<String>()
        .to_lowercase()
        .nfd()
        .collect()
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

    fn save_custom_model(&self, path: &str) -> Result<(), StoreError> {
        self.record(|document, _| {
            edit::set_value(
                document.as_table_mut(),
                "customModel",
                toml_edit::Value::from(path),
            );
        })
    }
}

impl PluginStore for ConfigStore {
    fn save_enabled(&self, plugin_id: &PluginId, enabled: bool) -> Result<(), StoreError> {
        self.record(|document, _| {
            if let Some(plugins) =
                table_in(document.as_item_mut(), "plugins").and_then(Item::as_table_like_mut)
            {
                plugins.insert(plugin_id.as_str(), toml_edit::value(enabled));
            }
        })
    }

    fn settings(
        &self,
        plugin_id: &PluginId,
        decls: &[SettingDecl],
        secrets: SecretValues,
    ) -> Result<RecordedSettings, StoreError> {
        self.read_plugin_settings(plugin_id, decls, secrets)
    }

    fn save_settings(
        &self,
        plugin_id: &PluginId,
        decls: &[SettingDecl],
        values: &BTreeMap<String, Option<SettingValue>>,
    ) -> Result<(), StoreError> {
        self.save_plugin_settings(plugin_id, decls, values)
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

    fn save_onboarding(&self, progress: OnboardingProgress) -> Result<(), StoreError> {
        self.record(|document, _| {
            edit::set_value(
                document.as_table_mut(),
                "onboarding",
                toml_edit::Value::from(progress.id()),
            );
        })
    }

    fn save_models_folder(
        &self,
        folder: Option<&ModelsFolder>,
        destination: &ModelsPath,
        previous: Option<&PreviousModelsFolder>,
    ) -> Result<(), StoreError> {
        self.record(|document, file| {
            match folder {
                Some(folder) => edit::set_value(
                    document.as_table_mut(),
                    "modelsFolder",
                    toml_edit::Value::from(folder.text()),
                ),
                None => {
                    document.as_table_mut().remove("modelsFolder");
                }
            }
            let mut pending = file.previous_models_folder.clone();
            pending.retain(|entry| !same_folder(entry.path(), destination.path()));
            if let Some(previous) = previous
                && !same_folder(previous.path(), destination.path())
                && !pending
                    .iter()
                    .any(|entry| same_folder(entry.path(), previous.path()))
            {
                pending.push(previous.clone());
            }
            if pending != file.previous_models_folder {
                write_previous_models_folders(document.as_table_mut(), &pending);
            }
            if let Some(previous) = previous
                && let Some(custom) = &file.custom_model
                && let Some(rewritten) = rewritten_custom_model(previous, custom, destination)
            {
                edit::set_value(
                    document.as_table_mut(),
                    "customModel",
                    toml_edit::Value::from(rewritten),
                );
            }
        })
    }

    fn clear_previous_models_folder(
        &self,
        previous: &PreviousModelsFolder,
    ) -> Result<(), StoreError> {
        self.record(|document, file| {
            let mut remaining = file.previous_models_folder.clone();
            let before = remaining.len();
            remaining.retain(|entry| entry != previous);
            if remaining.len() != before {
                write_previous_models_folders(document.as_table_mut(), &remaining);
            }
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

#[cfg(test)]
mod tests;

#[cfg(test)]
mod onboarding_tests;

#[cfg(test)]
mod custom_model_tests;

#[cfg(test)]
mod test_files;
