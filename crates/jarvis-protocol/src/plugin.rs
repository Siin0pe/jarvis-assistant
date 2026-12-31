//! Plugin manifest `jarvis-plugin.toml` (spec §6.4) and plugin state.
//!
//! The manifest's types and the API line live in `manifest`, built on the
//! leaves `interface` and `settings`; `manifest` is checked by `validate`,
//! and what the plugins of a build need of one another by `requirements`.
//! This module keeps the lifecycle of a running plugin and re-exports the
//! rest, so moving a type between those modules changes no caller.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub(crate) mod access;
mod account;
pub(crate) mod card;
mod core;
mod interface;
mod manifest;
mod manifest_error;
mod requirements;
mod rules;
mod settings;
mod validate;

pub use access::{MailUse, PathLookup, ToolAsk, ToolEffect};
pub use account::AccountDecl;
pub use card::{CardField, CardFieldKind};
pub use core::{CORE_PLUGIN, CORE_TOOLS, CoreToolName};
pub use interface::{FrontSurface, HomeCredit, HomeRead, HomeSurface, PluginWindow};
pub use manifest::{
    EngineSurface, McpServerDecl, PLUGIN_API, PluginManifest, PluginMeta, PluginPermission,
    SUGGESTION_MAX_CHARS, ToolPolicy,
};
pub use manifest_error::{DuplicateKind, ManifestError};
pub use requirements::{RequirementError, Requirements};
pub use rules::{FileOpener, ToolRules};
pub use settings::{SettingDecl, SettingKind, SettingValue};

/// Lifecycle of a plugin, published with `plugin.state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
#[ts(export)]
pub enum PluginState {
    /// Disabled by the user.
    Disabled,
    /// Being launched.
    Starting,
    /// On, with a required setting still empty: not launched, so it gives no
    /// tool, until `plugin.configure` fills it.
    NeedsSettings,
    /// Running.
    Running,
    /// Crashed, being restarted.
    Restarting {
        /// Restart attempt, 1 to 3.
        attempt: u8,
    },
    /// Disabled after three crashes; the user is notified.
    Failed {
        /// Last error.
        reason: String,
    },
}

/// A plugin as listed by `plugin.list` (EF-11).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PluginInfo {
    /// Its manifest: surfaces and rights.
    pub manifest: PluginManifest,
    /// Its state.
    pub state: PluginState,
    /// The text of its icon's file (`[plugin] icon`), `None` when it names
    /// none or the file cannot be used. Untrusted: shown as an image only.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub icon_svg: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plugin_state_says_how_it_stands() {
        assert_eq!(
            serde_json::to_value(PluginState::NeedsSettings).unwrap(),
            serde_json::json!({ "status": "needs_settings" })
        );
        assert_eq!(
            serde_json::to_value(PluginState::Restarting { attempt: 2 }).unwrap(),
            serde_json::json!({ "status": "restarting", "attempt": 2 })
        );
        assert_eq!(
            serde_json::to_value(PluginState::Failed {
                reason: "boom".into()
            })
            .unwrap(),
            serde_json::json!({ "status": "failed", "reason": "boom" })
        );
    }
}
