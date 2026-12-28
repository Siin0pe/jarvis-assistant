//! The plugin manifest `jarvis-plugin.toml` (spec §6.4): its types, the API
//! line and the error a refused manifest gives. It is built on the leaves
//! `plugin/interface.rs` and `plugin/settings.rs` for the surfaces and
//! settings it holds, and `plugin/validate.rs` checks it.
//!
//! Field names are `camelCase` in TOML and JSON alike, like every serialized
//! type of the protocol (`defaultEnabled`, `untrustedOutput`, `confirmWhen`; the
//! spec's example used `snake_case`, see ADR-0012). Unknown fields are
//! refused so a typo never silently drops a setting.

use std::fmt;

use serde::de::value::MapAccessDeserializer;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use ts_rs::TS;

use super::access::ToolAccess;
use super::interface::{FrontSurface, InterfaceSurface};
use super::settings::SettingDecl;
use crate::ids::PluginId;
use crate::tool::{Localized, ToolLabel};
use crate::verdict::PermissionReason;

/// Plugin API line supported by this build (ENF-06). A plugin of API 1 stays
/// compatible across the whole 1.x line.
pub const PLUGIN_API: &str = "1";

/// The longest suggestion phrase of a tool, in characters (JAR-544).
pub const SUGGESTION_MAX_CHARS: usize = 32;

/// A text written as one English string, as a plugin without translations
/// does, or as a table per language.
fn english_or_table<'de, D>(deserializer: D) -> Result<Localized, D::Error>
where
    D: Deserializer<'de>,
{
    struct Text;

    impl<'de> Visitor<'de> for Text {
        type Value = Localized;

        fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str("a string or a table of texts per language")
        }

        fn visit_str<E: serde::de::Error>(self, text: &str) -> Result<Localized, E> {
            Ok(Localized::new(text))
        }

        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Localized, A::Error> {
            Localized::deserialize(MapAccessDeserializer::new(map))
        }
    }

    deserializer.deserialize_any(Text)
}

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
    /// Name shown in the HUD, in each language (ADR-0175); the model reads
    /// the English one. A manifest may write one English string.
    #[serde(deserialize_with = "english_or_table")]
    pub name: Localized,
    /// What the plugin does for the user, one or two sentences shown under
    /// its name in the settings (EF-11), in each language like `name`.
    #[serde(deserialize_with = "english_or_table")]
    pub description: Localized,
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
    /// The hosts its network access reaches, as `api.search.brave.com`;
    /// needs the `network` permission. Empty with `network`: any host.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// The plugins it needs, as `jarvis.office`: turning it on turns them
    /// on, turning one of them off turns it off (ADR-0095).
    #[serde(default)]
    pub requires: Vec<PluginId>,
    /// Its icon, drawn by the HUD; required with a window
    /// (`[front.window]`), which its icon opens.
    #[serde(default)]
    #[ts(optional)]
    pub icon: Option<PluginIcon>,
}

/// A function's icon, in the full screen's bar of functions and in the
/// settings' list. The HUD draws each one itself, so a plugin chooses one
/// by name and brings no drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PluginIcon {
    /// A bell: reminders, alarms.
    Bell,
    /// A folder: files.
    Folder,
    /// A page of text: documents.
    Document,
    /// A screen: what the computer shows.
    Monitor,
    /// An open book: study, reading.
    Book,
    /// A magnifier: a search.
    Search,
    /// A pen: writing.
    Pen,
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
    /// Why the tool needs confirmation, if it does (rule 2). It gives the
    /// tool's default permission: « Demander » with a reason, « Toujours »
    /// without (ADR-0084).
    pub confirm: Option<PermissionReason>,
    /// Confirm only when this argument is present and not empty, for
    /// example `/attendees` for an event that invites people; needs
    /// `confirm`.
    pub confirm_when: Option<String>,
    /// What the tool does to the user's data: one value, so a combination
    /// the gate cannot judge (a shallow tool that writes, a read that changes
    /// nothing besides) cannot be written. A tool that changes something is
    /// the default.
    #[serde(default)]
    pub access: ToolAccess,
    /// Template of the sentence shown on the plan and the card, in each
    /// language, with arguments as JSON pointers in braces, for example
    /// `{ en = "Delete {/path}", fr = "Supprimer {/path}" }`. It names what
    /// the step acts on, never an identifier the user did not choose.
    pub summary: Option<Localized>,
    /// Template of the receipt the user reads once the tool has succeeded,
    /// in each language, with arguments in braces as in `summary`: what was
    /// done, in the past, for example
    /// `{ en = "Reminder cancelled", fr = "Rappel annulé" }`. The core adds
    /// the name of an object the call names by its id (ADR-0132). Only for a
    /// tool that changes something (`changes`); without it, the receipt
    /// says the summary is done.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub receipt: Option<Localized>,
    /// The tool's short name in each language, for the activity, for
    /// example `{ en = "Search the web", fr = "Chercher sur le web" }`.
    /// Without it the activity shows the summary, else the tool's name.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label: Option<ToolLabel>,
    /// JSON pointers of the arguments that are paths, for example `/path`.
    /// The gate canonicalizes them, checks the protected folders (rule 1) and
    /// sends the canonical values to the tool. For a tool whose access is not
    /// `readsShallow`, a path that holds a guarded folder is judged too
    /// (ADR-0054): give the paths the tool changes or walks, not their
    /// parent.
    #[serde(default)]
    pub paths: Vec<String>,
    /// JSON pointers of the arguments that name an object by an identifier
    /// a tool gave, for example `/id` for a reminder to cancel. The agent
    /// loop runs the model's call only when each value appeared in a tool
    /// result of the turn, so an identifier the model made up never reaches
    /// the plugin (ADR-0112).
    #[serde(default)]
    pub ids: Vec<String>,
    /// The argument the card shows as the exact value approved, as a JSON
    /// pointer to a string, for example `/with` for an invitation. Without
    /// it, the first of `paths`, else `confirm_when`.
    pub always_allow_by: Option<String>,
    /// `true` when the tool's result holds text from outside, which neither
    /// Jarvis nor the user wrote: a mail, a web page, a file. A step the
    /// model asks for after reading it is flagged on the card (ADR-0030).
    #[serde(default)]
    pub untrusted_output: bool,
    /// `true` when the tool gives figures that change, which the model only
    /// knows out of date: weather, prices, rates. While such a tool is on, a
    /// request for one of these is never answered from memory.
    #[serde(default)]
    pub live_data: bool,
    /// The sentence Jarvis says as the tool starts, in each language, when
    /// the tool takes long enough for the user to wonder, for example
    /// `{ en = "I'm looking at your screen.", fr = "Je regarde ton écran." }`.
    /// It takes the place of the spoken wait announcement, at the call
    /// rather than seconds later; the core says it, never the model
    /// (ADR-0108). Only for a tool that only reads (`reads`,
    /// `readsShallow`): any other has its plan announced already.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub slow: Option<Localized>,
    /// The request the full screen offers for this tool at rest, in each
    /// language, for example `{ en = "What time is it?", fr = "Quelle heure est-il ?" }`.
    /// From 1 to 32 characters, no control, invisible or line-separator
    /// character; the HUD sends the visible phrase as typed text.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub suggestion: Option<Localized>,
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

/// What a manifest declares that two items of may not share a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuplicateKind {
    /// A popup (`front.popups`).
    Popup,
    /// A widget (`front.widgets`).
    Widget,
    /// A radial menu entry (`interface.radial`).
    Radial,
    /// A shortcut (`interface.shortcuts`).
    Shortcut,
    /// A setting (`settings`).
    Setting,
    /// An MCP server (`engine.mcp`).
    Mcp,
    /// A tool (`engine.tools`).
    Tool,
    /// A plugin it needs (`plugin.requires`).
    Requirement,
}

impl DuplicateKind {
    /// The word an error message uses for the kind.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Popup => "popup",
            Self::Widget => "widget",
            Self::Radial => "radial",
            Self::Shortcut => "shortcut",
            Self::Setting => "setting",
            Self::Mcp => "mcp",
            Self::Tool => "tool",
            Self::Requirement => "requirement",
        }
    }
}

impl std::fmt::Display for DuplicateKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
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
    /// A description left empty.
    #[error("plugin {0} needs a description")]
    NoDescription(String),
    /// A plugin that lists itself among the plugins it needs.
    #[error("plugin {0} cannot require itself")]
    RequiresItself(String),
    /// A plugin it needs whose id is not `jarvis.<name>`.
    #[error("required plugin {0} must be jarvis.<name>")]
    BadRequirement(String),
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
    /// A path or identifier argument that is not a JSON pointer.
    #[error("argument {0} must be a JSON pointer such as /path")]
    BadPointer(String),
    /// A summary template whose braces do not hold a JSON pointer.
    #[error("summary {0:?}: write arguments as {{/pointer}}")]
    BadSummary(String),
    /// A receipt template left blank, or whose braces do not hold a JSON
    /// pointer.
    #[error("receipt {0:?}: write arguments as {{/pointer}}")]
    BadReceipt(String),
    /// A receipt on a tool that changes nothing: it has nothing to tell.
    #[error("tool {0} changes nothing and cannot have a receipt")]
    ReceiptWithoutChange(String),
    /// A tool that only reads (`access = "reads"` or `"readsShallow"`) and
    /// needs confirmation.
    #[error("tool {0} only reads and cannot need confirmation")]
    ReadOnlyConfirm(String),
    /// A tool that names the argument to confirm by (`confirmWhen`) but no
    /// reason to confirm (`confirm`).
    #[error("tool {0} says confirmWhen without confirm")]
    ConfirmWhenWithoutConfirm(String),
    /// A tool that changes nothing (`access = "changesNothing"`) and needs
    /// confirmation: it would be shown as a mere read.
    #[error("tool {0} changes nothing and cannot need confirmation")]
    ChangesNothingBeside(String),
    /// Two items of one kind of a manifest share a name.
    #[error("duplicate {kind} name {name}")]
    Duplicate {
        /// What the two are.
        kind: DuplicateKind,
        /// The repeated name.
        name: String,
    },
    /// A path is absolute or leaves the plugin folder.
    #[error("path {0} must stay inside the plugin folder")]
    BadPath(String),
    /// A window's page is not an HTML file in a folder of its own.
    #[error("window page {0} must be an .html file in a folder of the plugin")]
    BadWindowPage(String),
    /// A window with no icon in `[plugin]` to open it.
    #[error("a plugin with a window needs an icon in [plugin]")]
    WindowWithoutIcon,
    /// A widget command outside [`WIDGET_COMMANDS`](crate::WIDGET_COMMANDS).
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
    /// A theme token outside [`THEME_TOKENS`](crate::THEME_TOKENS), or a
    /// value that is not `#RRGGBB`.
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
    /// A tool that is not `read_only` declares `slow`: its plan already
    /// says the step.
    #[error("tool {0} is slow but not read-only: its plan says the step")]
    SlowAnnounced(String),
    /// A suggestion phrase that is empty, longer than
    /// [`SUGGESTION_MAX_CHARS`], or holds a control, invisible or
    /// line-separator character.
    #[error(
        "tool {0} suggestion must be 1 to 32 characters with no control, invisible or line-separator character"
    )]
    BadSuggestion(String),
    /// A setting whose options or default do not match its kind.
    #[error("setting {0}: options or default do not match its kind")]
    BadSetting(String),
    /// Keys that are not modifiers then one key, such as `Ctrl+Shift+R`.
    #[error("shortcut {0} is not modifiers then one key")]
    BadShortcut(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duplicate_names_its_kind_as_it_always_did() {
        for (kind, word) in [
            (DuplicateKind::Popup, "popup"),
            (DuplicateKind::Widget, "widget"),
            (DuplicateKind::Radial, "radial"),
            (DuplicateKind::Shortcut, "shortcut"),
            (DuplicateKind::Setting, "setting"),
            (DuplicateKind::Mcp, "mcp"),
            (DuplicateKind::Tool, "tool"),
            (DuplicateKind::Requirement, "requirement"),
        ] {
            let error = ManifestError::Duplicate {
                kind,
                name: "x".into(),
            };
            assert_eq!(error.to_string(), format!("duplicate {word} name x"));
        }
    }

    #[test]
    fn a_tool_policy_defaults_to_changing_something() {
        let policy: ToolPolicy = toml::from_str("name = \"files.delete\"").unwrap();
        assert_eq!(policy.name, "files.delete");
        assert_eq!(policy.confirm, None);
        assert_eq!(policy.confirm_when, None);
        assert!(!policy.access.reads_only());
        assert!(!policy.access.shallow());
        assert_eq!(policy.summary, None);
        assert_eq!(policy.paths, Vec::<String>::new());
        assert_eq!(policy.always_allow_by, None);
        assert!(!policy.untrusted_output);
        assert_eq!(policy.suggestion, None);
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
