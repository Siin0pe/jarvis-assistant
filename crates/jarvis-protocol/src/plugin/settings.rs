//! The settings a plugin declares, filled in the HUD (`plugin.configure`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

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
    /// Label shown in the HUD.
    pub label: String,
    /// Kind of value.
    pub kind: SettingKind,
    /// Choices, for `choice` only.
    #[serde(default)]
    pub options: Vec<String>,
    /// Value used until the user sets one; never for a secret.
    pub default: Option<SettingValue>,
    /// The plugin cannot start without it: the HUD asks for it on enable.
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
