//! Plugin manifest `jarvis-plugin.toml` (spec §6.4) and plugin state.
//!
//! Field names are `camelCase` in TOML and JSON alike, like every serialized
//! type of the protocol (`defaultEnabled`, `readOnly`, `confirmWhen`; the
//! spec's example used `snake_case`, see ADR-0012). Unknown fields are
//! refused so a typo never silently drops a setting.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PluginId;
use crate::tool::ToolLabel;
use crate::verdict::PermissionReason;

mod interface;
mod settings;
mod validate;

pub use interface::{
    EventScope, FrontSurface, InterfaceSurface, RadialAction, RadialEntry, Shortcut, THEME_TOKENS,
    WIDGET_COMMANDS, Widget, WidgetSlot, event_scope,
};
pub use settings::{SettingDecl, SettingKind, SettingValue};

/// Plugin API line supported by this build (ENF-06). A plugin of API 1 stays
/// compatible across the whole 1.x line.
pub const PLUGIN_API: &str = "1";

/// A plugin manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PluginMeta {
    /// Identifier, `jarvis.<name>`.
    pub id: PluginId,
    /// Name shown in the HUD.
    pub name: String,
    /// What the plugin does for the user, one or two sentences shown under
    /// its name in the settings (EF-11, JAR-154).
    pub description: String,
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
    /// The hosts its network access reaches, as `api.search.brave.com`,
    /// shown in the settings (« Se connecte à … », JAR-154); needs the
    /// `network` permission. Empty with `network`: any host.
    #[serde(default)]
    pub hosts: Vec<String>,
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
    /// The conversation: requests and answers, and notices, for
    /// widgets that show them.
    Conversation,
    /// Notices outside a turn ([`crate::notice::PLUGIN_NOTICE_METHOD`]),
    /// for example a new mail; spoken ones obey quiet hours.
    Notify,
}

/// `[engine]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct EngineSurface {
    /// MCP servers, launched as child processes by the plugin host.
    #[serde(default)]
    pub mcp: Vec<McpServerDecl>,
    /// Folder of Markdown skills, relative to the plugin.
    pub skills: Option<String>,
    /// Turn events the plugin subscribes to. None is called yet, so a
    /// manifest that names one is refused (ADR-0062).
    #[serde(default)]
    pub hooks: Vec<HookTopic>,
    /// What the `PermissionGate` must know about the tools.
    #[serde(default)]
    pub tools: Vec<ToolPolicy>,
}

/// What the core's `PermissionGate` knows about one tool (ADR-0007), to
/// announce it, validate it and check its paths. A tool not listed here
/// never runs (ADR-0053): list every tool of the plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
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
    /// `true` when the tool only reads: no announcement and no validation
    /// in the `actions` mode. Unless it is also `shallow`, a folder that
    /// holds a guarded one is judged as a change would be (ADR-0054).
    #[serde(default)]
    pub read_only: bool,
    /// `true` when a `read_only` tool reads only the path it is given and
    /// what is directly in it, never what is below: a listing of one folder.
    /// Only then is a parent of a guarded folder not judged. Without it, the
    /// gate assumes the tool walks the tree below its paths and could return
    /// what is inside the data folder, a folder the user forbids or a
    /// protected folder, so it is refused or asked as a change would be
    /// (ADR-0054). Ignored for a tool that is not `read_only`.
    #[serde(default)]
    pub shallow: bool,
    /// Template of the sentence shown on the plan and the card, with
    /// arguments as JSON pointers in braces, for example
    /// `"Supprimer {/path}"`.
    pub summary: Option<String>,
    /// The tool's short name in each language, for the activity, for
    /// example `{ en = "Search the web", fr = "Chercher sur le web" }`.
    /// Without it the activity shows the summary, else the tool's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<ToolLabel>,
    /// JSON pointers of the arguments that are paths, for example `/path`.
    /// The gate canonicalizes them, checks the protected folders (rule 1) and
    /// sends the canonical values to the tool. For a tool that is not
    /// `read_only` and `shallow`, a path that holds a guarded folder is
    /// judged too (ADR-0054): give the paths the tool changes or walks, not
    /// their parent.
    #[serde(default)]
    pub paths: Vec<String>,
    /// The argument « always allow » keeps for a tool that confirms, as a
    /// JSON pointer to a string, for example `/to` for a mail: « always »
    /// then allows that recipient only. Without it, the first of `paths`.
    /// Ignored for a system command, which is never allowed for good
    /// (ADR-0028).
    pub always_allow_by: Option<String>,
    /// `true` when the tool's result holds text from outside, which neither
    /// Jarvis nor the user wrote: a mail, a web page, a file. A step the
    /// model asks for after reading it is flagged on the card (ADR-0030).
    #[serde(default)]
    pub untrusted_output: bool,
}

/// One MCP server of a plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct McpServerDecl {
    /// Name, unique within the plugin.
    pub name: String,
    /// Binary name, shipped as a sidecar.
    pub bin: String,
}

/// Turn events open to plugins: planned, a manifest that names one is refused
/// for now (ADR-0062).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum HookTopic {
    /// Before the engine runs: may add context, read-only.
    #[serde(rename = "turn.before")]
    TurnBefore,
    /// After `turn.ended`.
    #[serde(rename = "turn.after")]
    TurnAfter,
}

/// Plugin id of the tools the core provides itself.
pub const CORE_PLUGIN: &str = "jarvis.core";

/// Tools the core gives the model, under [`CORE_PLUGIN`]: `ui.show` opens a
/// HUD view, `load_skill` returns a skill's Markdown (spec §6.2),
/// `settings.get` and `settings.set` read and change Jarvis's own settings,
/// never the permissions (JAR-192), `memory.remember` keeps a lasting
/// preference the user states (JAR-177), and `plugins.enable` turns a plugin
/// on again (JAR-176). Reminders are a plugin
/// (`jarvis.reminders`), not the core (spec §5, principle 1).
pub const CORE_TOOLS: &[&str] = &[
    "ui.show",
    "load_skill",
    "settings.get",
    "settings.set",
    "memory.remember",
    "plugins.enable",
];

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
    /// A description left empty.
    #[error("plugin {0} needs a description")]
    NoDescription(String),
    /// A host that is not a lowercase DNS name, as `api.search.brave.com`.
    #[error("host {0:?} is not a lowercase DNS name")]
    BadHost(String),
    /// Hosts listed without the `network` permission.
    #[error("plugin {0} lists hosts without the network permission")]
    HostsWithoutNetwork(String),
    /// A binary or tool name with characters outside `[a-z0-9_-]` (`.` allowed in tool names).
    #[error("{field} {value} has forbidden characters")]
    BadName {
        /// Which field.
        field: &'static str,
        /// The value.
        value: String,
    },
    /// Turn hooks, which Jarvis does not call yet (ADR-0062).
    #[error("plugin {0} subscribes to turn hooks, which Jarvis does not call yet")]
    HooksNotCalled(String),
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
    #[error("tool {0} cannot be readOnly and need confirmation")]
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
    /// Keys that are not modifiers then one key, such as `Ctrl+Shift+R`.
    #[error("shortcut {0} is not modifiers then one key")]
    BadShortcut(String),
}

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
    fn a_tool_policy_defaults_to_changing_something() {
        let policy: ToolPolicy = toml::from_str("name = \"files.delete\"").unwrap();
        assert_eq!(policy.name, "files.delete");
        assert_eq!(policy.confirm, None);
        assert_eq!(policy.confirm_when, None);
        assert!(!policy.read_only);
        assert!(!policy.shallow);
        assert_eq!(policy.summary, None);
        assert_eq!(policy.paths, Vec::<String>::new());
        assert_eq!(policy.always_allow_by, None);
        assert!(!policy.untrusted_output);
    }

    #[test]
    fn the_core_plugin_and_its_tools_are_named() {
        assert_eq!(CORE_PLUGIN, "jarvis.core");
        assert_eq!(
            CORE_TOOLS,
            [
                "ui.show",
                "load_skill",
                "settings.get",
                "settings.set",
                "memory.remember",
                "plugins.enable"
            ]
        );
    }

    #[test]
    fn a_plugin_state_says_how_it_stands() {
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

    #[test]
    fn a_manifest_error_says_what_to_fix() {
        assert_eq!(
            ManifestError::UnsupportedApi { found: "2".into() }.to_string(),
            "plugin API 2 is not supported (expected 1)"
        );
        assert_eq!(
            ManifestError::BadId("websearch".into()).to_string(),
            "plugin id websearch must start with `jarvis.`"
        );
    }
}
