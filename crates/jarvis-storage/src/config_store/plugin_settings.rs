//! The plugins' own settings: the plain values under
//! `[pluginSettings."<plugin id>"]` of `config.toml`, the secrets in the
//! system credential store under `<plugin id>/<key>`, never in the file.

use std::collections::BTreeMap;

use jarvis_protocol::{
    PluginId, RecordedSettings, SecretValues, SettingDecl, SettingKind, SettingValue, StoreError,
};
use toml_edit::Item;

use super::ConfigStore;
use crate::config::Config;
use crate::config::edit::table_in;
use crate::secrets::Secrets;

/// The table of `config.toml` that holds the plugins' plain values.
const TABLE: &str = "pluginSettings";

/// The name of `key`'s secret in the credential store.
fn secret_name(plugin_id: &PluginId, key: &str) -> String {
    format!("{}/{key}", plugin_id.as_str())
}

impl ConfigStore {
    /// The credential store, or why a secret cannot be kept.
    fn secret_store(&self, error: fn(String) -> StoreError) -> Result<&Secrets, StoreError> {
        self.secrets
            .as_ref()
            .ok_or_else(|| error("the system has no credential store for the secrets".to_owned()))
    }

    /// The values recorded for `decls`; see [`jarvis_protocol::PluginStore::settings`].
    pub(super) fn read_plugin_settings(
        &self,
        plugin_id: &PluginId,
        decls: &[SettingDecl],
        secrets: SecretValues,
    ) -> Result<RecordedSettings, StoreError> {
        let mut file = Config::load(&self.path).map_err(|err| StoreError::Read(err.to_string()))?;
        let mut plain = file.plugin_settings.remove(plugin_id);
        let mut recorded = RecordedSettings::default();
        for decl in decls {
            if decl.kind == SettingKind::Secret {
                let name = secret_name(plugin_id, &decl.key);
                let value = self
                    .secret_store(StoreError::Read)?
                    .get(&name)
                    .map_err(|err| StoreError::Read(err.to_string()))?;
                let Some(value) = value else { continue };
                // Copies of the key, here and below: the trait lends the declarations.
                recorded.secrets_set.push(decl.key.clone());
                if secrets == SecretValues::Read {
                    recorded
                        .values
                        .insert(decl.key.clone(), SettingValue::Text(value));
                }
                continue;
            }
            let Some(value) = plain.as_mut().and_then(|values| values.remove(&decl.key)) else {
                continue;
            };
            if !value.fits(decl) {
                return Err(StoreError::Read(format!(
                    "{}: the value of {:?} for {plugin_id} does not fit its setting",
                    self.path.display(),
                    decl.key
                )));
            }
            recorded.values.insert(decl.key.clone(), value);
        }
        Ok(recorded)
    }

    /// Records `values`; see [`jarvis_protocol::PluginStore::save_settings`].
    /// The file first, then the credential store.
    pub(super) fn save_plugin_settings(
        &self,
        plugin_id: &PluginId,
        decls: &[SettingDecl],
        values: &BTreeMap<String, Option<SettingValue>>,
    ) -> Result<(), StoreError> {
        let is_secret = |key: &str| {
            decls
                .iter()
                .any(|decl| decl.key == key && decl.kind == SettingKind::Secret)
        };
        let (secrets, plain): (Vec<_>, Vec<_>) = values.iter().partition(|(key, _)| is_secret(key));
        if !plain.is_empty() {
            self.record(|document, _| {
                let Some(table) = table_in(document.as_item_mut(), TABLE)
                    .and_then(|all| table_in(all, plugin_id.as_str()))
                    .and_then(Item::as_table_like_mut)
                else {
                    return;
                };
                for (key, value) in &plain {
                    match value {
                        Some(value) => {
                            table.insert(key, toml_edit::value(toml_value(value)));
                        }
                        None => {
                            table.remove(key);
                        }
                    }
                }
            })?;
        }
        if secrets.is_empty() {
            return Ok(());
        }
        let store = self.secret_store(StoreError::Write)?;
        for (key, value) in secrets {
            let name = secret_name(plugin_id, key);
            let done = match value {
                Some(SettingValue::Text(text)) => store.set(&name, text),
                Some(_) => {
                    return Err(StoreError::Write(format!(
                        "the secret {key:?} takes a text"
                    )));
                }
                None => store.delete(&name).map(|_existed| ()),
            };
            done.map_err(|err| StoreError::Write(err.to_string()))?;
        }
        Ok(())
    }
}

/// `value` as `config.toml` holds it.
fn toml_value(value: &SettingValue) -> toml_edit::Value {
    match value {
        SettingValue::Bool(on) => (*on).into(),
        SettingValue::Number(number) => (*number).into(),
        SettingValue::Text(text) => text.as_str().into(),
    }
}

#[cfg(test)]
mod tests;
