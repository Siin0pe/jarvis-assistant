//! Plugin manifest (spec §6.5, ADR-0004).
//!
//! Each built-in plugin ships a `plugin.toml`. Unknown fields are refused so
//! a typo never silently drops a setting.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PluginId;

/// What a plugin is and what it brings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PluginManifest {
    /// Identifier, for example `jarvis.files`.
    pub id: PluginId,
    /// Name shown in the HUD.
    pub name: String,
    /// Plugin version (semver).
    pub version: String,
    /// Names of the tools the plugin's MCP server exposes.
    #[serde(default)]
    pub tools: Vec<String>,
    /// Resources the plugin reaches outside its process.
    #[serde(default)]
    pub capabilities: Vec<PluginCapability>,
    /// Engine surface: the MCP server and its skills.
    pub engine: Option<EngineSurface>,
    /// Front surface: widgets shown in the HUD.
    #[serde(default)]
    pub widgets: Vec<Widget>,
}

impl PluginManifest {
    /// Parses a `plugin.toml`.
    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }
}

/// A resource a plugin reaches, shown to the user in the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PluginCapability {
    /// Internet access.
    Network,
    /// Reading or writing the user's files.
    Files,
    /// Screen captures.
    Screen,
    /// Driving Word, `PowerPoint` or Excel.
    Office,
    /// Reading or sending mail.
    Mail,
    /// Reading or changing the agenda.
    Agenda,
    /// Typing into other applications.
    Keyboard,
}

/// The MCP server launched by the plugin host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct EngineSurface {
    /// Executable, relative to the plugin folder.
    pub command: String,
    /// Arguments.
    #[serde(default)]
    pub args: Vec<String>,
    /// Markdown skill files, loaded on demand with `load_skill`.
    #[serde(default)]
    pub skills: Vec<String>,
}

/// A Web Component shown in a sandboxed iframe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct Widget {
    /// Where it is shown.
    pub slot: WidgetSlot,
    /// Custom element tag, for example `jarvis-files-recent`.
    pub element: String,
    /// JavaScript entry, relative to the plugin folder.
    pub entry: String,
    /// Event types the widget may receive through `postMessage`.
    #[serde(default)]
    pub events: Vec<String>,
}

/// HUD slots open to plugins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum WidgetSlot {
    /// Left panel.
    #[serde(rename = "panel.left")]
    PanelLeft,
    /// Right panel.
    #[serde(rename = "panel.right")]
    PanelRight,
    /// Bottom dock.
    #[serde(rename = "dock.bottom")]
    DockBottom,
    /// Toast notification.
    #[serde(rename = "overlay.toast")]
    OverlayToast,
}

/// Lifecycle of a plugin's process, published with `plugin.state`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PluginStatus {
    /// Being launched.
    Starting,
    /// Running.
    Running,
    /// Crashed, being restarted.
    Restarting,
    /// Disabled by the user, or after three crashes.
    Disabled,
}
