//! Plugin manifest `jarvis-plugin.toml` (spec §6.4) and plugin state.
//!
//! The manifest's types and the API line live in `manifest`, built on the
//! leaves `interface` and `settings`; `manifest` is checked by `validate`,
//! and what the plugins of a build need of one another by `requirements`.
//! This module keeps the lifecycle of a running plugin and re-exports the
//! rest, so moving a type between those modules changes no caller.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod access;
mod core;
mod interface;
mod manifest;
mod manifest_error;
mod requirements;
mod rules;
mod settings;
mod validate;

pub use access::{MailUse, PathLookup, ToolAccess};
pub use core::{CORE_PLUGIN, CORE_TOOLS, CoreToolName};
pub use interface::{
    EventScope, FrontSurface, InterfaceSurface, PluginWindow, RadialAction, RadialEntry, Shortcut,
    THEME_TOKENS, WIDGET_COMMANDS, Widget, WidgetSlot, event_scope,
};
pub use manifest::{
    EngineSurface, HookTopic, McpServerDecl, PLUGIN_API, PluginIcon, PluginManifest, PluginMeta,
    PluginPermission, SUGGESTION_MAX_CHARS, ToolPolicy,
};
pub use manifest_error::{DuplicateKind, ManifestError};
pub use requirements::{RequirementError, Requirements};
pub use rules::{FileOpener, ToolConfirmation, ToolEffect, ToolRules};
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
