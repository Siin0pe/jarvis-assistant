//! `PermissionGate` decisions (ADR-0007).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::tool::ToolCall;

/// What the `PermissionGate` decides for a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Decision {
    /// Runs without confirmation.
    Allow,
    /// Refused (protected folder).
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

/// A confirmation card shown in the HUD.
///
/// `call` holds the arguments exactly as they will run: what is approved is
/// what runs (ADR-0007 §5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionRequest {
    /// The call waiting for confirmation, with its path arguments already
    /// canonicalized by the gate: these exact arguments are sent to the tool.
    pub call: ToolCall,
    /// Why it needs confirmation.
    pub reason: PermissionReason,
    /// One sentence for the card, built by the core from the parsed
    /// arguments, for example "Supprimer Documents\\brouillon.docx".
    pub summary: String,
}

/// The user's answer to a confirmation card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UserDecision {
    /// Run this call only.
    AllowOnce,
    /// Run it, and never ask again for this precise command.
    AlwaysAllow,
    /// Do not run it.
    Deny,
}

/// A rule of `permissions.toml` (spec §6.6), for example "always allow
/// `files.delete` when `/path` is in `C:\\Users\\me\\Documents\\Drafts\\*`".
///
/// Applied by the core's `PermissionGate`, never by the plugin. Fields stay
/// `snake_case`, as in the TOML file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PermissionRule {
    /// Tool name.
    pub tool: String,
    /// JSON pointer of the argument the rule looks at, for example `/path` or `/to`.
    pub argument: String,
    /// Glob matched against that argument, after path canonicalization.
    pub pattern: String,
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
    /// `false` turns every confirmation off; the HUD shows a warning first.
    pub confirmations_enabled: bool,
    /// Rules of `permissions.toml`, including the "always allow" ones.
    pub rules: Vec<PermissionRule>,
    /// Protected folders. The core refuses a list without the Jarvis
    /// configuration folder.
    pub protected_folders: Vec<String>,
}
