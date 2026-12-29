//! The plugin manifest `jarvis-plugin.toml` (spec §6.4): its types and the
//! API line. It is built on the leaves `plugin/interface.rs` and
//! `plugin/settings.rs` for the surfaces and settings it holds;
//! `plugin/validate.rs` checks it, and `plugin/manifest_error.rs` says why one
//! is refused.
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

use super::access::{MailUse, PathLookup, ToolAccess};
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
    /// How the gate resolves a missing folder segment in `paths` (ADR-0092):
    /// `exact` or `spokenFolders`. Without it, reading tools (`reads`,
    /// `readsShallow`, `changesNothing`) use `spokenFolders` and changing
    /// tools (`changes`) stay `exact`; a tool that changes state without
    /// modifying files on disk (for example opening an existing folder)
    /// declares `pathLookup = "spokenFolders"`. Requires `paths` and no
    /// `confirm`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub path_lookup: Option<PathLookup>,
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
    /// The argument, as `/withContent`, where the gate writes whether the
    /// deletion was approved for a folder with its content (ADR-0130). The
    /// gate always writes it, over what the model sent: a tool that deletes
    /// takes a folder that is not empty only when it is `true`, whatever
    /// happened to the folder since the gate looked.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub content_by: Option<String>,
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
    /// `true` when the tool receives what the user said in the conversation
    /// (`_meta["jarvis/said"]`) and may mark a refused call as unrun
    /// (`_meta["jarvis/unrun"]`, ADR-0182, ADR-0184). Reserved to the
    /// built-in plugins allowed to read the user's words; refused on any
    /// other plugin's manifest.
    #[serde(default)]
    pub hears_request: bool,
    /// What the tool does for the user's mails: `reads`, `drafts` or `sends`.
    /// Without it, the tool is taken to touch no mail. A tool that sends
    /// names its recipients in `to` and `cc`, so an address nothing gave is
    /// refused before the card.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub mail: Option<MailUse>,
    /// The extensions of the files the tool opens, lowercase and without
    /// their dot, for example `["docx"]`: the core reads such a file with it
    /// as soon as the user attaches it to a request, before the model answers
    /// (ADR-0126). Only for a tool that only reads and whose one path, in
    /// `paths`, is an argument of its own.
    #[serde(default)]
    pub opens: Vec<String>,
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

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(policy.path_lookup, None);
        assert_eq!(policy.always_allow_by, None);
        assert!(!policy.untrusted_output);
        assert!(!policy.hears_request);
        assert_eq!(policy.suggestion, None);
    }
}
