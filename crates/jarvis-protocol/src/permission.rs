//! `PermissionGate` decisions (ADR-0007).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PlanId;
use crate::plugin::ToolPolicy;
use crate::tool::ToolCall;

/// What the `PermissionGate` decides for a tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Decision {
    /// Runs without confirmation.
    Allow,
    /// Refused: Jarvis's own data folder, a rule, or a path the gate could
    /// not check.
    Deny,
    /// Needs the user's confirmation on a card.
    Ask,
}

/// Why a call needs confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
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
    /// A path in a protected folder (JAR-122, ADR-0028): asked in every
    /// [`ValidationMode`], whatever the rules allow, and for this access
    /// only. The card offers no « always »: lasting access is given by
    /// taking the folder off the list, in the settings.
    ProtectedFolder,
}

/// When the user validates tool calls before they run (settings screen).
///
/// A path in a protected folder is asked in every mode, `off` included, and
/// Jarvis's own data folder is refused in every mode (rule 1, ADR-0028).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ValidationMode {
    /// Never ask. The HUD shows a warning before switching to it.
    Off,
    /// Ask only for the sensitive tools of the spec: deletion, system
    /// command, mail, invitation (`ToolPolicy::confirm`). Default.
    #[default]
    Sensitive,
    /// Also ask before any tool that changes something (not `readOnly` in the manifest).
    Actions,
    /// Ask before every tool call.
    All,
}

/// One tool call of a [`ToolPlan`], as the user sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlannedCall {
    /// The call, with its path arguments already canonicalized by the gate:
    /// these exact arguments are sent to the tool (ADR-0007 §5).
    pub call: ToolCall,
    /// One sentence built by the core from the parsed arguments and the
    /// tool's `summary` template, for example "supprimer
    /// Documents\\brouillon.docx".
    pub summary: String,
    /// `true` when the tool only reads (`ToolPolicy::read_only`).
    pub read_only: bool,
    /// The spec's reason to confirm, for a sensitive tool.
    pub reason: Option<PermissionReason>,
    /// `true` when the user must validate this call before it runs, given
    /// the [`ValidationMode`] and the rules.
    pub needs_validation: bool,
}

/// What Jarvis is about to do: the tool calls of one model response.
///
/// Jarvis always says it first, the same way, whether or not a validation
/// follows: `tool.plan` is published, its `announcement` is shown in the HUD
/// and spoken when the voice is on. Then either nothing needs validation and
/// the calls run, or `permission.request` asks "Je continue ?" and the turn
/// waits for the answer.
///
/// Announced only when worth it: at least one call changes something or
/// needs validation. A step of read-only calls with nothing to validate runs
/// without a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ToolPlan {
    /// Identifier, answered by `permission.decide`.
    pub id: PlanId,
    /// The calls, in the order they will run.
    pub calls: Vec<PlannedCall>,
    /// "Je vais …", built by the core from the summaries, for example "Je
    /// vais supprimer brouillon.docx et envoyer le mail à Paul."
    pub announcement: String,
    /// The tools whose results, text from outside (`untrustedOutput`), the
    /// model read earlier in this turn, in the order first read. Not empty:
    /// the step may come from that text rather than from the user, and the
    /// card says so (ADR-0030).
    pub untrusted_sources: Vec<String>,
}

/// A validation card: the turn is suspended until the user answers.
///
/// It carries the whole plan, so the HUD can rebuild it after a reload
/// (`status`) and the CLI can show it. The user answers by voice or by text:
/// the card's buttons, the CLI, or "oui" / "non" typed or said. "oui" is
/// `allow_once`, "non" is `deny`; any other request interrupts the turn and
/// starts a new one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionRequest {
    /// The plan announced just before; the calls with `needsValidation`
    /// wait for the answer, the others run with them.
    pub plan: ToolPlan,
}

/// The user's answer to a confirmation card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum UserDecision {
    /// Run these calls this time.
    AllowOnce,
    /// Run them, and never ask again: for a sensitive call (a tool with a
    /// `confirm` reason), for this precise value of the argument its
    /// manifest names (`alwaysAllowBy`, a mail's recipient), else of its
    /// path (ADR-0007, ADR-0028); for a call asked only by the
    /// [`ValidationMode`], for the tool. Never for a system command, nor
    /// for a call in a protected folder: these run this time only.
    AlwaysAllow,
    /// Run none of them; the model is told the user refused.
    Deny,
}

/// A rule of `permissions.toml` (spec §6.6), for example "always allow
/// `files.delete` when `/path` is in `C:\\Users\\me\\Documents\\Drafts\\*`",
/// or "always allow `web.search`" (no argument, no pattern).
///
/// Applied by the core's `PermissionGate`, never by the plugin. Fields are
/// `camelCase`, like the rest of `permissions.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PermissionRule {
    /// Tool name.
    pub tool: String,
    /// JSON pointer of the argument the rule looks at, for example `/path` or
    /// `/to`. `None`, with no `pattern`: every call of the tool, refused for
    /// an `allow` on a tool that asks for confirmation ([`Self::check`]).
    pub argument: Option<String>,
    /// Glob matched against that argument, after path canonicalization.
    /// Set exactly when `argument` is.
    pub pattern: Option<String>,
    /// What to do when it matches.
    pub effect: Decision,
}

/// Why a [`PermissionRule`] is refused (`permission.update` answers
/// `invalid_argument` with it).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RuleError {
    /// `argument` and `pattern` must be set together.
    #[error("rule for {0}: argument and pattern go together")]
    Incomplete(String),
    /// `argument` is not a JSON pointer.
    #[error("rule for {0}: the argument must be a JSON pointer")]
    BadPointer(String),
    /// "Always allow" on a whole tool that asks for confirmation (mail.send,
    /// files.delete): it would allow every call (ADR-0007).
    #[error("{0} asks for confirmation: allow one precise value, not the whole tool")]
    WholeConfirmedTool(String),
}

impl PermissionRule {
    /// Checks the rule against the policy of its tool, `None` when the
    /// manifest does not list the tool.
    ///
    /// # Errors
    ///
    /// - [`RuleError::BadPointer`] when `argument` is not a JSON pointer;
    /// - [`RuleError::Incomplete`] when only one of `argument` and `pattern`
    ///   is set, or the pattern is blank;
    /// - [`RuleError::WholeConfirmedTool`] for an "always allow" on a whole
    ///   tool that asks for confirmation (ADR-0007).
    pub fn check(&self, policy: Option<&ToolPolicy>) -> Result<(), RuleError> {
        match (&self.argument, &self.pattern) {
            (Some(argument), Some(pattern)) => {
                if !argument.starts_with('/') {
                    return Err(RuleError::BadPointer(self.tool.clone()));
                }
                if pattern.trim().is_empty() {
                    return Err(RuleError::Incomplete(self.tool.clone()));
                }
                Ok(())
            }
            (None, None) => {
                let confirmed = policy.is_some_and(|p| p.confirm.is_some());
                if confirmed && self.effect == Decision::Allow {
                    Err(RuleError::WholeConfirmedTool(self.tool.clone()))
                } else {
                    Ok(())
                }
            }
            _ => Err(RuleError::Incomplete(self.tool.clone())),
        }
    }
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
    /// Protected folders: a path in one is asked every time (ADR-0028).
    /// Taking a folder off the list gives lasting access to it. Jarvis's
    /// data folder is not listed: it is refused in any case.
    pub protected_folders: Vec<String>,
    /// Folders the user forbids: a path in one is refused with no question,
    /// whatever the rules, the validation mode and the answer (ADR-0028).
    /// Empty unless the user fills it; a `permissions.toml` without it
    /// reads as empty.
    pub forbidden_folders: Vec<String>,
}
