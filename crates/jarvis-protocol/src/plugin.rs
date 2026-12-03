//! Plugin manifest `jarvis-plugin.toml` (spec §6.4) and plugin state.
//!
//! Field names are `snake_case` in TOML and JSON alike, as in the spec's
//! example. Unknown fields are refused so a typo never silently drops a
//! setting.

use std::collections::{BTreeMap, HashSet};
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PluginId;

/// Plugin API line supported by this build (ENF-06). A plugin of API 1 stays
/// compatible across the whole 1.x line.
pub const PLUGIN_API: &str = "1";

/// A plugin manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PluginManifest {
    /// Identity and rights.
    pub plugin: PluginMeta,
    /// Engine surface: MCP servers, skills, hooks.
    pub engine: Option<EngineSurface>,
    /// Front surface: HUD widgets.
    pub front: Option<FrontSurface>,
    /// Interface surface: theme and radial menu.
    pub interface: Option<InterfaceSurface>,
}

/// `[plugin]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PluginMeta {
    /// Identifier, `jarvis.<name>`.
    pub id: PluginId,
    /// Name shown in the HUD.
    pub name: String,
    /// Plugin version (semver).
    pub version: String,
    /// API line, must equal [`PLUGIN_API`].
    pub api: String,
    /// Enabled on first launch.
    #[serde(default = "enabled_by_default")]
    pub default_enabled: bool,
    /// Rights shown in the settings (EF-11).
    #[serde(default)]
    pub permissions: Vec<PluginPermission>,
}

fn enabled_by_default() -> bool {
    true
}

/// What a plugin reaches outside its process (the "Accès" column, spec §6.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PluginPermission {
    /// Internet access.
    Network,
    /// The user's files, outside protected folders.
    Files,
    /// Screen captures.
    Screen,
    /// System commands.
    SystemCommands,
    /// Word, `PowerPoint` and Excel documents.
    Office,
    /// The mailbox.
    Mail,
    /// The agenda.
    Agenda,
    /// The clipboard (selected text).
    Clipboard,
}

/// `[engine]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct EngineSurface {
    /// MCP servers, launched as child processes by the plugin host.
    #[serde(default)]
    pub mcp: Vec<McpServerDecl>,
    /// Folder of Markdown skills, relative to the plugin.
    pub skills: Option<String>,
    /// Turn events the plugin subscribes to.
    #[serde(default)]
    pub hooks: Vec<HookTopic>,
}

/// One MCP server of a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct McpServerDecl {
    /// Name, unique within the plugin.
    pub name: String,
    /// Binary name, shipped as a sidecar.
    pub bin: String,
}

/// Turn events open to plugins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum HookTopic {
    /// Before the engine runs: may add context, read-only.
    #[serde(rename = "turn.before")]
    TurnBefore,
    /// After `turn.ended`.
    #[serde(rename = "turn.after")]
    TurnAfter,
}

/// `[front]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct FrontSurface {
    /// Widgets mounted by the `WidgetHost`.
    #[serde(default)]
    pub widgets: Vec<Widget>,
}

/// A Web Component shown in the HUD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Widget {
    /// Identifier, unique within the plugin.
    pub id: String,
    /// JavaScript entry, relative to the plugin.
    pub entry: String,
    /// Where it is shown.
    pub slot: WidgetSlot,
    /// Core events forwarded to the widget through `postMessage`.
    #[serde(default)]
    pub events: Vec<String>,
}

/// HUD slots open to widgets.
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

/// `[interface]` section: declarative data only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct InterfaceSurface {
    /// Theme tokens, for example `accent = "#6FD3F2"`.
    #[serde(default)]
    pub tokens: BTreeMap<String, String>,
    /// Commands added to the radial menu.
    #[serde(default)]
    pub radial: Vec<String>,
}

/// Why a manifest is refused.
#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    /// Not valid TOML, a missing field or an unknown field.
    #[error("invalid manifest: {0}")]
    Parse(#[from] toml::de::Error),
    /// Another API line than this build's.
    #[error("plugin API {found} is not supported (expected {PLUGIN_API})")]
    UnsupportedApi {
        /// API line of the manifest.
        found: String,
    },
    /// The id does not start with `jarvis.`.
    #[error("plugin id {0} must start with `jarvis.`")]
    BadId(String),
    /// The plugin contributes to no surface.
    #[error("plugin {0} has no surface")]
    NoSurface(String),
    /// Two MCP servers or two widgets share a name.
    #[error("duplicate {kind} name {name}")]
    Duplicate {
        /// `mcp` or `widget`.
        kind: &'static str,
        /// The repeated name.
        name: String,
    },
    /// A path is absolute or leaves the plugin folder.
    #[error("path {0} must stay inside the plugin folder")]
    BadPath(String),
}

impl PluginManifest {
    /// Parses and validates a `jarvis-plugin.toml`.
    pub fn from_toml(text: &str) -> Result<Self, ManifestError> {
        let manifest: Self = toml::from_str(text)?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Checks what the types cannot express.
    pub fn validate(&self) -> Result<(), ManifestError> {
        let meta = &self.plugin;
        if meta.api != PLUGIN_API {
            return Err(ManifestError::UnsupportedApi {
                found: meta.api.clone(),
            });
        }
        let name = meta.id.as_str().strip_prefix("jarvis.");
        if name.is_none_or(str::is_empty) {
            return Err(ManifestError::BadId(meta.id.to_string()));
        }
        if self.engine.is_none() && self.front.is_none() && self.interface.is_none() {
            return Err(ManifestError::NoSurface(meta.id.to_string()));
        }
        if let Some(engine) = &self.engine {
            unique("mcp", engine.mcp.iter().map(|m| m.name.as_str()))?;
            if let Some(skills) = &engine.skills {
                relative(skills)?;
            }
        }
        if let Some(front) = &self.front {
            unique("widget", front.widgets.iter().map(|w| w.id.as_str()))?;
            for widget in &front.widgets {
                relative(&widget.entry)?;
            }
        }
        Ok(())
    }
}

fn unique<'a>(
    kind: &'static str,
    names: impl Iterator<Item = &'a str>,
) -> Result<(), ManifestError> {
    let mut seen = HashSet::new();
    for name in names {
        if !seen.insert(name) {
            return Err(ManifestError::Duplicate {
                kind,
                name: name.to_owned(),
            });
        }
    }
    Ok(())
}

fn relative(path: &str) -> Result<(), ManifestError> {
    let inside = Path::new(path)
        .components()
        .all(|c| matches!(c, Component::Normal(_) | Component::CurDir));
    if inside && !path.is_empty() {
        Ok(())
    } else {
        Err(ManifestError::BadPath(path.to_owned()))
    }
}

/// Lifecycle of a plugin, published with `plugin.state`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "status",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
#[ts(export)]
pub enum PluginState {
    /// Disabled by the user.
    Disabled,
    /// Being launched.
    Starting,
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
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PluginInfo {
    /// Its manifest: surfaces and rights.
    pub manifest: PluginManifest,
    /// Its state.
    pub state: PluginState,
}
