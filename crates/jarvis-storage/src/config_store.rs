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
use std::path::PathBuf;

use jarvis_protocol::{
    CoreSettings, ModelProfileId, OnboardingProgress, PluginId, PluginStore, ProfileStore,
    RecordedSettings, SecretValues, SettingDecl, SettingValue, SettingsStore, ShortcutAction,
    StoreError, Theme,
};
use parking_lot::Mutex;
use serde::Serialize;
use toml_edit::{DocumentMut, Item};

use crate::StorageError;
use crate::config::edit::table_in;
use crate::config::{Config, ModelsFolder, edit};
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

    /// Records `modelsFolder` alone in `config.toml`: the chosen models
    /// folder, or removes the key when `None` (ADR-0128).
    ///
    /// # Errors
    ///
    /// [`StoreError::Write`] when the file cannot be read or written.
    pub fn save_models_folder(&self, folder: Option<&ModelsFolder>) -> Result<(), StoreError> {
        self.record(|document, _| match folder {
            Some(folder) => edit::set_value(
                document.as_table_mut(),
                "modelsFolder",
                toml_edit::Value::from(folder.text()),
            ),
            None => {
                document.as_table_mut().remove("modelsFolder");
            }
        })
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
        let config = toml_file::parse::<Config>(&self.path, &text).map_err(storage_error)?;
        let mut document: DocumentMut = text.parse().map_err(|err: toml_edit::TomlError| {
            StoreError::Write(format!("{}: {err}", self.path.display()))
        })?;
        change(&mut document, &config);
        toml_file::write_text(&self.path, &document.to_string()).map_err(storage_error)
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
