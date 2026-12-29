//! The settings a plugin declares, filled in the HUD (`plugin.configure`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::tool::Localized;

/// A setting of the plugin, filled in the HUD (`plugin.configure`).
///
/// The values reach the plugin's MCP servers as environment variables
/// `JARVIS_SETTING_<KEY>`; a change restarts the plugin. Secrets are kept
/// in the system credential store and never sent back to the HUD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct SettingDecl {
    /// Key, `[a-z0-9_-]+`, unique within the plugin.
    pub key: String,
    /// Label shown in the HUD, in each of Jarvis's languages.
    pub label: Localized,
    /// Kind of value.
    pub kind: SettingKind,
    /// Choices, for `choice` only.
    #[serde(default)]
    pub options: Vec<String>,
    /// Value used until the user sets one; never for a secret.
    pub default: Option<SettingValue>,
    /// The plugin does not start without it: it stays
    /// [`NeedsSettings`](super::PluginState::NeedsSettings) until it is filled.
    #[serde(default)]
    pub required: bool,
}

/// Kind of a plugin setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SettingKind {
    /// Free text.
    Text,
    /// A secret (API key, password): stored in the system credential store.
    Secret,
    /// On or off.
    Bool,
    /// A whole number.
    Number,
    /// One of `options`.
    Choice,
    /// A folder or file, canonicalized and checked against the protected
    /// folders by the core.
    Path,
}

/// A setting value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged)]
#[ts(export)]
pub enum SettingValue {
    /// For `bool`.
    Bool(bool),
    /// For `number`.
    Number(i64),
    /// For `text`, `secret`, `choice`, `path`.
    Text(String),
}

impl SettingValue {
    /// Whether the value suits the setting: right kind, and one of the
    /// options for a `choice`. The core checks `plugin.configure` with it.
    #[must_use]
    pub fn fits(&self, decl: &SettingDecl) -> bool {
        match (self, decl.kind) {
            (Self::Bool(_), SettingKind::Bool)
            | (Self::Number(_), SettingKind::Number)
            | (Self::Text(_), SettingKind::Text | SettingKind::Secret | SettingKind::Path) => true,
            (Self::Text(choice), SettingKind::Choice) => decl.options.contains(choice),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Localized, SettingDecl, SettingKind, SettingValue};

    fn decl(kind: SettingKind, options: &[&str]) -> SettingDecl {
        SettingDecl {
            key: "k".into(),
            label: Localized::en_fr("Label", "Libellé"),
            kind,
            options: options.iter().copied().map(str::to_owned).collect(),
            default: None,
            required: false,
        }
    }

    #[test]
    fn a_value_must_have_the_kind_its_setting_declares() {
        assert!(SettingValue::Bool(true).fits(&decl(SettingKind::Bool, &[])));
        assert!(SettingValue::Number(3).fits(&decl(SettingKind::Number, &[])));
        for kind in [SettingKind::Text, SettingKind::Secret, SettingKind::Path] {
            assert!(
                SettingValue::Text("x".into()).fits(&decl(kind, &[])),
                "{kind:?}"
            );
        }
        assert!(!SettingValue::Bool(true).fits(&decl(SettingKind::Text, &[])));
        assert!(!SettingValue::Number(3).fits(&decl(SettingKind::Bool, &[])));
        assert!(!SettingValue::Text("x".into()).fits(&decl(SettingKind::Bool, &[])));
        assert!(!SettingValue::Text("x".into()).fits(&decl(SettingKind::Choice, &["y"])));
        assert!(!SettingValue::Bool(true).fits(&decl(SettingKind::Choice, &["y"])));
    }

    #[test]
    fn a_choice_takes_only_its_declared_options() {
        let choice = decl(SettingKind::Choice, &["fr", "be"]);
        assert!(SettingValue::Text("fr".into()).fits(&choice));
        assert!(!SettingValue::Text("de".into()).fits(&choice));
    }
}
