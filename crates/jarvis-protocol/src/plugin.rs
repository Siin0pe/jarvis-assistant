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
    /// Settings the user fills in the HUD (`[[settings]]`).
    #[serde(default)]
    pub settings: Vec<SettingDecl>,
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
    /// The conversation: requests and answers, reminders and notices, for
    /// widgets that show them.
    Conversation,
    /// Notices outside a turn ([`crate::settings::PLUGIN_NOTICE_METHOD`]),
    /// for example a new mail; spoken ones obey quiet hours.
    Notify,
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
    /// Confirm only when this argument is present and not empty, for
    /// example `/attendees` for an event that invites people; needs
    /// `confirm`.
    pub confirm_when: Option<String>,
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
    /// Core events forwarded to the widget through `postMessage`, filtered
    /// by [`event_scope`]: tool and permission events only for this plugin's
    /// own calls, conversation events only with the `conversation` right.
    #[serde(default)]
    pub events: Vec<String>,
    /// Commands the widget may send, among [`WIDGET_COMMANDS`]. The HUD's
    /// `WidgetHost` refuses any other, and stamps `pluginId` on `tool.run`
    /// itself: a widget only runs its own plugin's tools, and they go through
    /// the announcement and validation like any other call.
    #[serde(default)]
    pub commands: Vec<String>,
}

/// Commands a widget may be allowed to send.
pub const WIDGET_COMMANDS: &[&str] = &[
    "turn.submit",
    "turn.interrupt",
    "speech.stop",
    "listen.wake",
    "tool.run",
];

/// Who may see an event, for the widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventScope {
    /// No private content: states, telemetry.
    Public,
    /// Tool calls and cards: forwarded only when they concern the widget's
    /// own plugin (a plan when at least one of its calls is).
    OwnCalls,
    /// The user's requests and the answers: needs the `conversation` right.
    Conversation,
}

/// Scope of a core event type for widgets: `None` for an unknown type and
/// for `ui.show`, which is for the HUD only.
#[must_use]
pub fn event_scope(event_type: &str) -> Option<EventScope> {
    Some(match event_type {
        "turn.started" | "turn.delta" | "notice" | "reminder.due" | "reminder.changed" => {
            EventScope::Conversation
        }
        "tool.plan"
        | "tool.call"
        | "tool.progress"
        | "tool.result"
        | "permission.request"
        | "permission.decision" => EventScope::OwnCalls,
        "turn.ended" | "speech.state" | "listen.state" | "telemetry.tick" | "plugin.state"
        | "model.health" | "profile.changed" | "voice.output" | "theme.changed"
        | "settings.changed" | "update.state" | "voice.health" | "voice.level" => {
            EventScope::Public
        }
        _ => return None,
    })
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
    /// A theme the user may choose in the settings (`theme.select`), one at
    /// a time; keys among [`THEME_TOKENS`], values `#RRGGBB`. Tokens left
    /// out keep the Jarvis default.
    #[serde(default)]
    pub tokens: BTreeMap<String, String>,
    /// Entries added to the radial menu.
    #[serde(default)]
    pub radial: Vec<RadialEntry>,
    /// Global keyboard shortcuts, working in any application (EF-22: act on
    /// the selected text). The user can change or remove them; one already
    /// taken is skipped with a notice.
    #[serde(default)]
    pub shortcuts: Vec<Shortcut>,
}

/// A global keyboard shortcut.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Shortcut {
    /// Identifier, unique within the plugin.
    pub id: String,
    /// What it does, shown in the settings.
    pub label: String,
    /// Default keys: modifiers among `Ctrl`, `Alt`, `Shift`, `Win`, then one
    /// key (`A`–`Z`, `0`–`9`, `F1`–`F24`, `Space`), joined by `+`, for
    /// example `Ctrl+Alt+R`.
    pub keys: String,
    /// What it does, as a radial entry.
    pub action: RadialAction,
}

/// Plugin id of the tools the core provides itself.
pub const CORE_PLUGIN: &str = "jarvis.core";

/// Tools the core gives the model, under [`CORE_PLUGIN`]: reminders and
/// HUD views. They go through the announcement and validation like any tool;
/// `reminder.list` is read-only.
pub const CORE_TOOLS: &[&str] = &[
    "reminder.create",
    "reminder.list",
    "reminder.update",
    "reminder.done",
    "reminder.snooze",
    "reminder.cancel",
    "ui.show",
];

/// Theme tokens a plugin may set.
pub const THEME_TOKENS: &[&str] = &[
    "accent",
    "accent_text",
    "surface",
    "surface_text",
    "danger",
    "orb_idle",
    "orb_listening",
    "orb_thinking",
    "orb_speaking",
];

/// One entry of the radial menu.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct RadialEntry {
    /// Identifier, unique within the plugin.
    pub id: String,
    /// Text shown in the menu.
    pub label: String,
    /// What it does.
    pub action: RadialAction,
}

/// What a radial menu entry does. In TOML, `action = { prompt = "…" }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RadialAction {
    /// Sends this request to Jarvis, as if typed (`turn.submit`).
    Prompt(String),
    /// Runs this tool of the plugin, without arguments (`tool.run`); it is
    /// announced and validated like any other call. Must be listed in
    /// `[engine] tools`.
    Tool(String),
    /// Opens this widget of the plugin.
    Widget(String),
}

/// A setting of the plugin, filled in the HUD (`plugin.configure`).
///
/// The values reach the plugin's MCP servers as environment variables
/// `JARVIS_SETTING_<KEY>`; a change restarts the plugin. Secrets are kept
/// in the Windows Credential Manager and never sent back to the HUD.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum SettingKind {
    /// Free text.
    Text,
    /// A secret (API key, password): stored in the Credential Manager.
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
    /// A widget command outside [`WIDGET_COMMANDS`].
    #[error("widgets may not send {0}")]
    ForbiddenCommand(String),
    /// A widget event that needs a right the plugin does not declare.
    #[error("event {event} needs the {permission:?} permission")]
    MissingPermission {
        /// The event.
        event: String,
        /// The right to declare.
        permission: PluginPermission,
    },
    /// A theme token outside [`THEME_TOKENS`], or a value that is not `#RRGGBB`.
    #[error("theme token {name} = {value:?} is not allowed")]
    BadToken {
        /// Token name.
        name: String,
        /// Its value.
        value: String,
    },
    /// A radial entry points to a tool or widget the manifest does not declare.
    #[error("radial entry targets unknown {kind} {name}")]
    UnknownTarget {
        /// `tool` or `widget`.
        kind: &'static str,
        /// The target.
        name: String,
    },
    /// A label left empty.
    #[error("{0} needs a label")]
    EmptyLabel(String),
    /// A setting whose options or default do not match its kind.
    #[error("setting {0}: options or default do not match its kind")]
    BadSetting(String),
    /// Keys that are not modifiers then one key, such as `Ctrl+Alt+R`.
    #[error("shortcut {0} is not modifiers then one key")]
    BadShortcut(String),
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
        if !is_slug(name) || meta.id.as_str() == CORE_PLUGIN {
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
            .filter(|i| !i.tokens.is_empty() || !i.radial.is_empty() || !i.shortcuts.is_empty());
        // Settings alone are not a contribution.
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
                if let Some(pointer) = &tool.confirm_when
                    && (tool.confirm.is_none() || !pointer.starts_with('/'))
                {
                    return Err(ManifestError::BadPointer(pointer.clone()));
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
                for event in &widget.events {
                    // `ui.show` has no scope: it is for the HUD only.
                    if !EVENT_TYPES.contains(&event.as_str()) || event_scope(event).is_none() {
                        return Err(ManifestError::UnknownEvent(event.clone()));
                    }
                    if event_scope(event) == Some(EventScope::Conversation)
                        && !meta.permissions.contains(&PluginPermission::Conversation)
                    {
                        return Err(ManifestError::MissingPermission {
                            event: event.clone(),
                            permission: PluginPermission::Conversation,
                        });
                    }
                }
                if let Some(bad) = widget
                    .commands
                    .iter()
                    .find(|c| !WIDGET_COMMANDS.contains(&c.as_str()))
                {
                    return Err(ManifestError::ForbiddenCommand(bad.clone()));
                }
            }
        }
        if let Some(interface) = &self.interface {
            self.validate_interface(interface)?;
        }
        self.validate_settings()
    }

    fn validate_interface(&self, interface: &InterfaceSurface) -> Result<(), ManifestError> {
        for (name, value) in &interface.tokens {
            if !THEME_TOKENS.contains(&name.as_str()) || !is_hex_color(value) {
                return Err(ManifestError::BadToken {
                    name: name.clone(),
                    value: value.clone(),
                });
            }
        }
        unique("radial", interface.radial.iter().map(|r| r.id.as_str()))?;
        unique(
            "shortcut",
            interface.shortcuts.iter().map(|s| s.id.as_str()),
        )?;
        for shortcut in &interface.shortcuts {
            if !is_shortcut(&shortcut.keys) {
                return Err(ManifestError::BadShortcut(shortcut.keys.clone()));
            }
        }
        let entries = interface
            .radial
            .iter()
            .map(|r| ("radial", &r.id, &r.label, &r.action))
            .chain(
                interface
                    .shortcuts
                    .iter()
                    .map(|s| ("shortcut", &s.id, &s.label, &s.action)),
            );
        for (what, id, label, action) in entries {
            name_check(what, id, false)?;
            if label.trim().is_empty() {
                return Err(ManifestError::EmptyLabel(id.clone()));
            }
            let (kind, name, known) = match action {
                RadialAction::Prompt(text) => {
                    if text.trim().is_empty() {
                        return Err(ManifestError::EmptyLabel(id.clone()));
                    }
                    continue;
                }
                RadialAction::Tool(tool) => (
                    "tool",
                    tool,
                    self.engine
                        .as_ref()
                        .is_some_and(|e| e.tools.iter().any(|t| &t.name == tool)),
                ),
                RadialAction::Widget(widget) => (
                    "widget",
                    widget,
                    self.front
                        .as_ref()
                        .is_some_and(|f| f.widgets.iter().any(|w| &w.id == widget)),
                ),
            };
            if !known {
                return Err(ManifestError::UnknownTarget {
                    kind,
                    name: name.clone(),
                });
            }
        }
        Ok(())
    }

    fn validate_settings(&self) -> Result<(), ManifestError> {
        unique("setting", self.settings.iter().map(|s| s.key.as_str()))?;
        for setting in &self.settings {
            name_check("setting", &setting.key, false)?;
            if setting.label.trim().is_empty() {
                return Err(ManifestError::EmptyLabel(setting.key.clone()));
            }
            let is_choice = setting.kind == SettingKind::Choice;
            let options_ok = is_choice != setting.options.is_empty();
            let default_ok = match (&setting.default, setting.kind) {
                (None, _) => true,
                (Some(_), SettingKind::Secret) => false,
                (Some(value), _) => value.fits(setting),
            };
            if !options_ok || !default_ok {
                return Err(ManifestError::BadSetting(setting.key.clone()));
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

fn is_shortcut(keys: &str) -> bool {
    let parts: Vec<&str> = keys.split('+').collect();
    let Some((key, modifiers)) = parts.split_last() else {
        return false;
    };
    let mut seen = Vec::new();
    for modifier in modifiers {
        if !["Ctrl", "Alt", "Shift", "Win"].contains(modifier) || seen.contains(modifier) {
            return false;
        }
        seen.push(modifier);
    }
    let function = key
        .strip_prefix('F')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=24).contains(&n));
    let single = key.len() == 1
        && key
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit());
    // A bare letter would catch normal typing: at least one modifier, and
    // not Shift alone.
    let modified = !modifiers.is_empty() && modifiers != ["Shift"];
    (single || function || *key == "Space") && (modified || function)
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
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
