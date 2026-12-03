//! Plugin manifest `jarvis-plugin.toml` (spec §6.4) and plugin state.
//!
//! Field names are `snake_case` in TOML and JSON alike, as in the spec's
//! example. Unknown fields are refused so a typo never silently drops a
//! setting.

use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::event::EVENT_TYPES;
use crate::ids::PluginId;
use crate::permission::PermissionReason;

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
    /// Turn events the plugin subscribes to. Their payload is defined with
    /// the plugin host (JAR-7); `turn.before` context reaches the engine
    /// through `TurnContext::extra_context`.
    #[serde(default)]
    pub hooks: Vec<HookTopic>,
    /// What the `PermissionGate` must know about the tools.
    #[serde(default)]
    pub tools: Vec<ToolPolicy>,
}

/// What the core's `PermissionGate` knows about one tool (ADR-0007), to
/// announce it, validate it and check its paths. A tool not listed here is
/// treated as changing something, with no path argument and a generic
/// summary: list the read-only tools so they run without announcement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ToolPolicy {
    /// Tool name, as listed by the MCP server.
    pub name: String,
    /// Why the tool needs confirmation, if it does (rule 2).
    pub confirm: Option<PermissionReason>,
    /// `true` when the tool only reads: no announcement, and no validation
    /// in the `actions` mode.
    #[serde(default)]
    pub read_only: bool,
    /// Template of the sentence shown on the plan and the card, with
    /// arguments as JSON pointers in braces, for example
    /// `"Supprimer {/path}"`.
    pub summary: Option<String>,
    /// JSON pointers of the arguments that are paths, for example `/path`.
    /// The gate canonicalizes them, checks the protected folders (rule 1) and
    /// sends the canonical values to the tool.
    #[serde(default)]
    pub paths: Vec<String>,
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
    /// A version that is not `MAJOR.MINOR.PATCH`.
    #[error("version {0} is not MAJOR.MINOR.PATCH")]
    BadVersion(String),
    /// A binary or tool name with characters outside `[a-z0-9_-]` (`.` allowed in tool names).
    #[error("{field} {value} has forbidden characters")]
    BadName {
        /// Which field.
        field: &'static str,
        /// The value.
        value: String,
    },
    /// The plugin contributes nothing: no section, or only empty ones.
    #[error("plugin {0} contributes nothing")]
    NoSurface(String),
    /// A widget asks for an event the core does not publish.
    #[error("unknown event {0}")]
    UnknownEvent(String),
    /// A path argument that is not a JSON pointer.
    #[error("argument {0} must be a JSON pointer such as /path")]
    BadPointer(String),
    /// A summary template whose braces do not hold a JSON pointer.
    #[error("summary {0:?}: write arguments as {{/pointer}}")]
    BadSummary(String),
    /// A tool both read-only and needing confirmation.
    #[error("tool {0} cannot be read_only and need confirmation")]
    ReadOnlyConfirm(String),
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
        // The id becomes a folder name (`<données>/plugins/<id>/`).
        let name = meta.id.as_str().strip_prefix("jarvis.").unwrap_or_default();
        if !is_slug(name) {
            return Err(ManifestError::BadId(meta.id.to_string()));
        }
        if !is_semver(&meta.version) {
            return Err(ManifestError::BadVersion(meta.version.clone()));
        }
        let engine = self
            .engine
            .as_ref()
            .filter(|e| !e.mcp.is_empty() || e.skills.is_some());
        let front = self.front.as_ref().filter(|f| !f.widgets.is_empty());
        let interface = self
            .interface
            .as_ref()
            .filter(|i| !i.tokens.is_empty() || !i.radial.is_empty());
        if engine.is_none() && front.is_none() && interface.is_none() {
            return Err(ManifestError::NoSurface(meta.id.to_string()));
        }
        if let Some(engine) = &self.engine {
            unique("mcp", engine.mcp.iter().map(|m| m.name.as_str()))?;
            unique("tool", engine.tools.iter().map(|t| t.name.as_str()))?;
            for server in &engine.mcp {
                name_check("bin", &server.bin, false)?;
            }
            for tool in &engine.tools {
                name_check("tool", &tool.name, true)?;
                if let Some(bad) = tool.paths.iter().find(|p| !p.starts_with('/')) {
                    return Err(ManifestError::BadPointer(bad.clone()));
                }
                if tool.read_only && tool.confirm.is_some() {
                    return Err(ManifestError::ReadOnlyConfirm(tool.name.clone()));
                }
                if let Some(summary) = &tool.summary
                    && !is_template(summary)
                {
                    return Err(ManifestError::BadSummary(summary.clone()));
                }
            }
            if let Some(skills) = &engine.skills {
                relative(skills)?;
            }
        }
        if let Some(front) = &self.front {
            unique("widget", front.widgets.iter().map(|w| w.id.as_str()))?;
            for widget in &front.widgets {
                relative(&widget.entry)?;
                if let Some(bad) = widget
                    .events
                    .iter()
                    .find(|e| !EVENT_TYPES.contains(&e.as_str()))
                {
                    return Err(ManifestError::UnknownEvent(bad.clone()));
                }
            }
        }
        Ok(())
    }
}

/// Text with `{/pointer}` placeholders: braces balanced, never nested,
/// each holding a JSON pointer.
fn is_template(s: &str) -> bool {
    let mut rest = s;
    while let Some(open) = rest.find(['{', '}']) {
        if rest[open..].starts_with('}') {
            return false;
        }
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            return false;
        };
        let pointer = &after[..close];
        if !pointer.starts_with('/') || pointer.contains('{') {
            return false;
        }
        rest = &after[close + 1..];
    }
    true
}

fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

fn name_check(field: &'static str, value: &str, dots: bool) -> Result<(), ManifestError> {
    let ok = value.split('.').all(is_slug) && (dots || !value.contains('.'));
    if ok {
        Ok(())
    } else {
        Err(ManifestError::BadName {
            field,
            value: value.to_owned(),
        })
    }
}

fn is_semver(version: &str) -> bool {
    let core = version.split(['-', '+']).next().unwrap_or_default();
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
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

/// A relative path with `/` separators that stays inside the plugin folder.
/// Checked on the text, so the result does not depend on the build platform.
fn relative(path: &str) -> Result<(), ManifestError> {
    let inside = !path.is_empty()
        && !path.starts_with('/')
        && !path.contains(['\\', ':'])
        && path.split('/').all(|segment| segment != "..");
    if inside {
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
