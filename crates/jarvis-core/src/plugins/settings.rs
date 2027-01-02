//! A plugin's own settings (`[[settings]]` of its manifest): read for its
//! settings screen (`plugin.settings`), changed by the user
//! (`plugin.configure`), and given to its servers at each start as
//! `JARVIS_SETTING_<KEY>`. The values go through the [`PluginStore`] port:
//! the secrets to the system credential store, never to a file, and never
//! back to the HUD.

use std::collections::BTreeMap;
use std::sync::Arc;

use jarvis_protocol::{
    CommandError, PluginEngineSpec, PluginId, PluginStore, RecordedSettings, SecretValues,
    SettingDecl, SettingKind, SettingValue,
};

/// What prefixes a setting's key in its server's environment.
pub(super) const ENV_PREFIX: &str = "JARVIS_SETTING_";

/// The name of the environment variable that carries `key`: upper case,
/// `-` as `_` (`api-key` gives `JARVIS_SETTING_API_KEY`). The
/// manifest allows only `[a-z0-9_-]` in a key.
#[must_use]
pub(super) fn env_name(key: &str) -> String {
    let mut name = String::with_capacity(ENV_PREFIX.len() + key.len());
    name.push_str(ENV_PREFIX);
    name.extend(key.chars().map(|c| match c {
        '-' => '_',
        other => other.to_ascii_uppercase(),
    }));
    name
}

/// A value as its environment variable holds it.
fn env_value(value: &SettingValue) -> String {
    match value {
        SettingValue::Bool(on) => on.to_string(),
        SettingValue::Number(number) => number.to_string(),
        SettingValue::Text(text) => text.clone(),
    }
}

/// The values a start of the plugin gets: each one recorded, else its
/// default.
fn with_defaults(decls: &[SettingDecl], mut recorded: RecordedSettings) -> RecordedSettings {
    for decl in decls {
        if let Some(default) = &decl.default {
            recorded
                .values
                .entry(decl.key.clone())
                .or_insert_with(|| default.clone());
        }
    }
    recorded
}

/// Whether `recorded` leaves a required setting of `decls` with no value, or
/// a blank one.
fn lacks_required(decls: &[SettingDecl], recorded: &RecordedSettings) -> bool {
    decls
        .iter()
        .filter(|decl| decl.required)
        .any(|decl| match recorded.values.get(&decl.key) {
            None => true,
            Some(SettingValue::Text(text)) => text.trim().is_empty(),
            Some(SettingValue::Bool(_) | SettingValue::Number(_)) => false,
        })
}

/// `spec` with the settings of the plugin in each server's environment,
/// read off the async threads (a file and the credential store); `None`
/// while a required one is empty. Never logged: the environment holds the
/// secrets.
///
/// # Errors
///
/// Why the settings cannot be read: the plugin does not start without them,
/// as a stored value Jarvis cannot read is an error, not an empty one.
pub(super) async fn launch_spec(
    store: &Arc<dyn PluginStore>,
    decls: &[SettingDecl],
    spec: &PluginEngineSpec,
) -> Result<Option<PluginEngineSpec>, String> {
    if decls.is_empty() {
        // A copy: the registry keeps the spec it launches again.
        return Ok(Some(spec.clone()));
    }
    let recorded = read(store, &spec.plugin_id, decls, SecretValues::Read).await?;
    let recorded = with_defaults(decls, recorded);
    if lacks_required(decls, &recorded) {
        return Ok(None);
    }
    let env: Vec<(String, String)> = recorded
        .values
        .iter()
        .map(|(key, value)| (env_name(key), env_value(value)))
        .collect();
    let mut spec = spec.clone();
    for server in &mut spec.servers {
        server.env.extend(env.iter().cloned());
    }
    Ok(Some(spec))
}

/// The values of `plugin_id`'s settings for its settings screen: each one
/// recorded or defaulted, the secrets only named.
///
/// # Errors
///
/// [`CommandError::Unavailable`] when the store cannot be read; the reason
/// is in the log.
pub(super) async fn screen(
    store: &Arc<dyn PluginStore>,
    plugin_id: &PluginId,
    decls: &[SettingDecl],
) -> Result<RecordedSettings, CommandError> {
    read(store, plugin_id, decls, SecretValues::Skipped)
        .await
        .map(|recorded| with_defaults(decls, recorded))
        .map_err(|error| {
            tracing::warn!(plugin_id = %plugin_id, %error, "plugin settings not read");
            CommandError::Unavailable {
                command: "plugin.settings".to_owned(),
            }
        })
}

/// Checks `values` against `decls`: every key declared, every value of its
/// setting's kind, a secret never emptied by an empty text.
///
/// # Errors
///
/// [`CommandError::InvalidArgument`] naming the first key refused.
pub(super) fn check(
    decls: &[SettingDecl],
    values: &BTreeMap<String, Option<SettingValue>>,
) -> Result<(), CommandError> {
    for (key, value) in values {
        let Some(decl) = decls.iter().find(|decl| &decl.key == key) else {
            return Err(invalid(format!("the plugin has no setting {key:?}")));
        };
        let Some(value) = value else { continue };
        if !value.fits(decl) {
            return Err(invalid(format!("{key:?} does not take this value")));
        }
        if decl.kind == SettingKind::Secret
            && matches!(value, SettingValue::Text(text) if text.is_empty())
        {
            return Err(invalid(format!("{key:?} cannot be set to an empty secret")));
        }
    }
    Ok(())
}

/// Records `values`, already checked, off the async threads.
///
/// # Errors
///
/// [`CommandError::Unavailable`] when the store refuses them; the reason
/// is in the log, never a value.
pub(super) async fn save(
    store: &Arc<dyn PluginStore>,
    plugin_id: &PluginId,
    decls: Vec<SettingDecl>,
    values: BTreeMap<String, Option<SettingValue>>,
) -> Result<(), CommandError> {
    let store = Arc::clone(store);
    // A copy: the blocking task takes its own, the warning keeps the caller's.
    let id = plugin_id.clone();
    let saved =
        tokio::task::spawn_blocking(move || store.save_settings(&id, &decls, &values)).await;
    let error = match saved {
        Ok(Ok(())) => return Ok(()),
        Ok(Err(err)) => err.to_string(),
        Err(err) => err.to_string(),
    };
    tracing::warn!(plugin_id = %plugin_id, %error, "plugin settings not recorded");
    Err(CommandError::Unavailable {
        command: "plugin.configure".to_owned(),
    })
}

/// Reads the settings off the async threads.
async fn read(
    store: &Arc<dyn PluginStore>,
    plugin_id: &PluginId,
    decls: &[SettingDecl],
    secrets: SecretValues,
) -> Result<RecordedSettings, String> {
    let store = Arc::clone(store);
    // Copies: the blocking task takes its own, the store's callers lend them.
    let id = plugin_id.clone();
    let decls = decls.to_vec();
    match tokio::task::spawn_blocking(move || store.settings(&id, &decls, secrets)).await {
        Ok(Ok(recorded)) => Ok(recorded),
        Ok(Err(err)) => Err(err.to_string()),
        Err(err) => Err(err.to_string()),
    }
}

fn invalid(reason: String) -> CommandError {
    CommandError::InvalidArgument { reason }
}

#[cfg(test)]
mod tests {
    use super::{
        BTreeMap, RecordedSettings, SettingDecl, SettingKind, SettingValue, check, env_name,
        lacks_required, with_defaults,
    };
    use jarvis_protocol::Localized;

    fn decl(key: &str, kind: SettingKind, default: Option<SettingValue>) -> SettingDecl {
        SettingDecl {
            key: key.to_owned(),
            label: Localized::en_fr(key, key),
            kind,
            options: Vec::new(),
            default,
            required: false,
        }
    }

    #[test]
    fn a_key_becomes_an_upper_case_variable_with_underscores() {
        assert_eq!(env_name("api-key"), "JARVIS_SETTING_API_KEY");
        assert_eq!(env_name("port_2"), "JARVIS_SETTING_PORT_2");
    }

    #[test]
    fn a_default_fills_only_a_value_not_recorded() {
        let decls = [
            decl("a", SettingKind::Number, Some(SettingValue::Number(1))),
            decl("b", SettingKind::Number, Some(SettingValue::Number(2))),
        ];
        let recorded = RecordedSettings {
            values: BTreeMap::from([("a".to_owned(), SettingValue::Number(9))]),
            secrets_set: Vec::new(),
        };
        let filled = with_defaults(&decls, recorded).values;
        assert_eq!(filled["a"], SettingValue::Number(9));
        assert_eq!(filled["b"], SettingValue::Number(2));
    }

    #[test]
    fn a_required_setting_with_no_value_or_a_blank_one_is_lacking() {
        let mut address = decl("address", SettingKind::Text, None);
        address.required = true;
        let decls = [address, decl("host", SettingKind::Text, None)];
        let holding = |key: &str, text: &str| RecordedSettings {
            values: BTreeMap::from([(key.to_owned(), SettingValue::Text(text.to_owned()))]),
            secrets_set: Vec::new(),
        };
        assert!(lacks_required(&decls, &RecordedSettings::default()));
        assert!(lacks_required(&decls, &holding("host", "x")));
        assert!(lacks_required(&decls, &holding("address", " ")));
        assert!(!lacks_required(&decls, &holding("address", "x")));
    }

    #[test]
    fn a_key_not_declared_a_wrong_kind_or_an_empty_secret_is_refused() {
        let decls = [
            decl("url", SettingKind::Text, None),
            decl("password", SettingKind::Secret, None),
        ];
        let one =
            |key: &str, value: Option<SettingValue>| BTreeMap::from([(key.to_owned(), value)]);
        assert!(check(&decls, &one("url", Some(SettingValue::Text("x".into())))).is_ok());
        assert!(check(&decls, &one("url", None)).is_ok());
        assert!(check(&decls, &one("password", None)).is_ok());
        assert!(check(&decls, &one("other", None)).is_err());
        assert!(check(&decls, &one("url", Some(SettingValue::Bool(true)))).is_err());
        assert!(
            check(
                &decls,
                &one("password", Some(SettingValue::Text(String::new())))
            )
            .is_err()
        );
    }
}
