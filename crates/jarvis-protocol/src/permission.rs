//! `PermissionGate` decisions (ADR-0007).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PlanId;
use crate::tool::ToolCall;

/// What the `PermissionGate` decides for a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Decision {
    /// Runs without confirmation.
    Allow,
    /// Refused (protected folder, or a rule).
    Deny,
    /// Needs the user's confirmation on a card.
    Ask,
}

/// Why a call needs confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum PermissionReason {
    /// A file deletion.
    DeleteFile,
    /// A system command.
    SystemCommand,
    /// Sending a mail.
    SendMail,
    /// Inviting other people.
    Invite,
}

/// When the user validates tool calls before they run (settings screen).
///
/// Protected folders are refused in every mode (rule 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ValidationMode {
    /// Never ask. The HUD shows a warning before switching to it.
    Off,
    /// Ask only for the sensitive tools of the spec: deletion, system
    /// command, mail, invitation (`ToolPolicy::confirm`). Default.
    #[default]
    Sensitive,
    /// Also ask before any tool that changes something (not `read_only`).
    Actions,
    /// Ask before every tool call.
    All,
}

/// One tool call of a [`ToolPlan`], as the user sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlannedCall {
    /// The call, with its path arguments already canonicalized by the gate:
    /// these exact arguments are sent to the tool (ADR-0007 §5).
    pub call: ToolCall,
    /// One sentence built by the core from the parsed arguments and the
    /// tool's `summary` template, for example "Supprimer
    /// Documents\\brouillon.docx".
    pub summary: String,
    /// `true` when the tool only reads (`ToolPolicy::read_only`).
    pub read_only: bool,
    /// The spec's reason to confirm, for a sensitive tool. `None` when it is
    /// asked only because of the [`ValidationMode`].
    pub reason: Option<PermissionReason>,
}

/// What Jarvis is about to do: the tool calls of one model response, shown
/// (and spoken when useful) before any of them runs.
///
/// Published as `tool.plan` when the step is worth announcing: at least one
/// call changes something or needs validation. A step of read-only calls
/// that need no validation runs without a plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolPlan {
    /// Identifier, answered by `permission.decide`.
    pub id: PlanId,
    /// The calls, in the order they will run.
    pub calls: Vec<PlannedCall>,
    /// Sentence spoken before the step when the voice is on, for example
    /// "Je supprime brouillon.docx et j'envoie le mail à Paul." `None`: shown
    /// only, or a card follows and its question is spoken instead.
    pub speech: Option<String>,
}

/// A validation card: the turn is suspended until the user answers.
///
/// Self-contained, so the HUD can rebuild it after a reload (`status`) and
/// the CLI can show it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionRequest {
    /// The plan it validates.
    pub plan_id: PlanId,
    /// The calls of the plan that need validation; the others run without it.
    pub calls: Vec<PlannedCall>,
    /// The question, shown and spoken, for example "Je supprime
    /// brouillon.docx, je continue ?". By voice, "oui" answers `allow_once`
    /// and "non" answers `deny`; any other request interrupts the turn and
    /// starts a new one.
    pub question: String,
}

/// The user's answer to a confirmation card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UserDecision {
    /// Run these calls this time.
    AllowOnce,
    /// Run them, and never ask again: for a sensitive call, for this precise
    /// command; for a call asked only by the [`ValidationMode`], for the tool.
    AlwaysAllow,
    /// Run none of them; the model is told the user refused.
    Deny,
}

/// A rule of `permissions.toml` (spec §6.6), for example "always allow
/// `files.delete` when `/path` is in `C:\\Users\\me\\Documents\\Drafts\\*`",
/// or "always allow `web.search`" (no argument, no pattern).
///
/// Applied by the core's `PermissionGate`, never by the plugin. Fields stay
/// `snake_case`, as in the TOML file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PermissionRule {
    /// Tool name.
    pub tool: String,
    /// JSON pointer of the argument the rule looks at, for example `/path` or
    /// `/to`. `None`, with no `pattern`: every call of the tool.
    pub argument: Option<String>,
    /// Glob matched against that argument, after path canonicalization.
    /// Set exactly when `argument` is.
    pub pattern: Option<String>,
    /// What to do when it matches.
    pub effect: Decision,
}

/// What the "Autorisations" settings screen shows and edits (spec §6.6, ADR-0007).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PermissionSettings {
    /// Version of the settings. `permission.update` is refused with
    /// `conflict` when it does not match the core's, so a stale copy never
    /// erases a rule added meanwhile by "always allow".
    pub revision: u32,
    /// When the user validates tool calls.
    pub validation: ValidationMode,
    /// Rules of `permissions.toml`, including the "always allow" ones.
    pub rules: Vec<PermissionRule>,
    /// Protected folders. The core refuses a list without the Jarvis
    /// configuration folder.
    pub protected_folders: Vec<String>,
}
