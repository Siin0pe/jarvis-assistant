//! `PermissionGate` decisions (ADR-0007).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PlanId;
use crate::plugin::ToolPolicy;
use crate::tool::ToolCall;
/// Defined in the leaf `verdict`, which `plugin` and `tool` import too:
/// none of them imports this module back (AGENTS.md, « Split by dependency
/// too »).
pub use crate::verdict::{Decision, PermissionReason};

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
    /// command, mail, invitation, a document edit (`ToolPolicy::confirm`).
    /// Default.
    #[default]
    Sensitive,
    /// Also ask before any tool that changes something (not `readOnly` in the manifest).
    Actions,
    /// Ask before every tool call.
    All,
}

/// One tool call of a [`ToolPlan`], as the user sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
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
    /// The exact value the user approves, shown as is on the card (a
    /// command, a path, a recipient): the string argument its manifest
    /// names (`alwaysAllowBy`), else its first path, else its `confirmWhen`
    /// argument, canonical for a path. `None` when the tool names none.
    pub value: Option<String>,
    /// The folder it acts in, canonical: its first path argument other than
    /// [`value`](Self::value), for example a command's working folder.
    pub folder: Option<String>,
    /// What « always allow » would keep for this call, so the card offers
    /// it only when the core would (ADR-0010, ADR-0028).
    pub always: AlwaysOffer,
}

/// What « always allow » keeps for a call, as the card offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum AlwaysOffer {
    /// Not offered: a system command, a path in a protected folder, a call
    /// with nothing to validate, or a sensitive tool with no string value to
    /// keep. The answer counts once.
    Never,
    /// This precise [`value`](PlannedCall::value), for a sensitive tool.
    Value,
    /// The whole tool, for a call asked only by the [`ValidationMode`].
    Tool,
}

impl AlwaysOffer {
    /// What a card offers for all of `calls`: « always » only when every
    /// call to validate offers the same kind, so the button says exactly
    /// what the answer keeps: a card mixing whole tools and precise values,
    /// or holding one call that cannot be kept, offers nothing.
    #[must_use]
    pub fn of_card(calls: &[PlannedCall]) -> Self {
        let mut asked = calls.iter().filter(|call| call.needs_validation);
        let Some(first) = asked.next() else {
            return Self::Never;
        };
        if asked.all(|call| call.always == first.always) {
            first.always
        } else {
            Self::Never
        }
    }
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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct ToolPlan {
    /// Identifier, answered by `permission.decide`.
    pub id: PlanId,
    /// The calls, in the order they will run.
    pub calls: Vec<PlannedCall>,
    /// "Je vais …", the sentence Jarvis says, written apart from the
    /// summaries: a file by its name, and a question at the end when a card
    /// waits, for example "Je vais supprimer brouillon.docx et envoyer le
    /// mail à Paul, d'accord ?"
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
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct PermissionRequest {
    /// The plan announced just before; the calls with `needsValidation`
    /// wait for the answer, the others run with them.
    pub plan: ToolPlan,
    /// Whether the card offers « always allow », and for what
    /// ([`AlwaysOffer::of_card`]); never after text from outside. The core
    /// takes « always » on a card that does not offer it as « once ».
    pub always: AlwaysOffer,
}

impl PermissionRequest {
    /// The card of `plan`, its « always » offer taken from its calls. A
    /// step that follows text from outside (`untrusted_sources`) runs this
    /// time only: a lasting rule would keep a value that text may have
    /// chosen (ADR-0030).
    #[must_use]
    pub fn new(plan: ToolPlan) -> Self {
        let always = if plan.untrusted_sources.is_empty() {
            AlwaysOffer::of_card(&plan.calls)
        } else {
            AlwaysOffer::Never
        };
        Self { plan, always }
    }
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
/// "always allow `web.search`" (no argument, no pattern), or "always ask
/// before `files.write`".
///
/// A rule with no argument is the tool's own permission, set in the
/// settings' plugin page: `allow` (« Toujours »), `ask` (« Demander ») or
/// `deny` (« Jamais ») for every call of the tool (ADR-0084).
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
    /// Set exactly when `argument` is. An `allow` rule matches a string
    /// only. A `deny` rule also matches a list holding a string it names,
    /// and any value it cannot read: a number, a boolean, `null`, an object,
    /// or a list holding one or another list. On the way to the argument it
    /// follows a list by index or through each element, and matches what it
    /// cannot follow: a value that is no object (ADR-0058).
    pub pattern: Option<String>,
    /// What to do when it matches. `deny` wins over `ask`, which wins over
    /// `allow`. An `ask` covers a whole tool only, and asks in every
    /// validation mode, `off` included (ADR-0084); one on an argument is
    /// refused ([`Self::check`]).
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
    /// `tool` is blank or has spaces around it: no call has that name.
    #[error("rule for {0:?}: the tool must be a tool's name")]
    NoTool(String),
    /// An `ask` rule on an argument: a tool is asked as a whole or not at
    /// all (ADR-0084).
    #[error("rule for {0}: an ask rule covers a whole tool")]
    AskValue(String),
}

impl PermissionRule {
    /// Checks the rule against the policy of its tool, `None` when the
    /// manifest does not list the tool (such a tool never runs, ADR-0053).
    ///
    /// # Errors
    ///
    /// - [`RuleError::NoTool`] when `tool` is blank or padded with spaces;
    /// - [`RuleError::AskValue`] for an `ask` rule on an argument;
    /// - [`RuleError::BadPointer`] when `argument` is not a JSON pointer;
    /// - [`RuleError::Incomplete`] when only one of `argument` and `pattern`
    ///   is set, or the pattern is blank;
    /// - [`RuleError::WholeConfirmedTool`] for an "always allow" on a whole
    ///   tool that asks for confirmation (ADR-0007).
    pub fn check(&self, policy: Option<&ToolPolicy>) -> Result<(), RuleError> {
        if self.tool.is_empty() || self.tool.trim() != self.tool {
            return Err(RuleError::NoTool(self.tool.clone()));
        }
        if self.effect == Decision::Ask && (self.argument.is_some() || self.pattern.is_some()) {
            return Err(RuleError::AskValue(self.tool.clone()));
        }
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
    /// erases a rule added meanwhile by "always allow". An update accepted
    /// on revision `n` makes the settings sent the current ones, at
    /// revision `n + 1` (wrapping): the sender knows them without asking
    /// again.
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ids::{PluginId, ToolCallId};

    fn planned(needs_validation: bool, always: AlwaysOffer) -> PlannedCall {
        PlannedCall {
            call: ToolCall {
                id: ToolCallId::new("c1"),
                plugin_id: PluginId::new("jarvis.files"),
                tool: "files.delete".into(),
                arguments: json!({}),
                decision: None,
                summary: None,
                label: None,
            },
            summary: "supprimer a.txt".into(),
            read_only: false,
            reason: None,
            needs_validation,
            value: None,
            folder: None,
            always,
        }
    }

    /// « Always » on a card would be silently partial if one call to
    /// validate could not keep it: the card then offers it to none.
    #[test]
    fn a_card_offers_always_only_when_every_asked_call_does() {
        use AlwaysOffer::{Never, Tool, Value};
        let card = |calls: &[(bool, AlwaysOffer)]| {
            let calls: Vec<_> = calls
                .iter()
                .map(|&(asked, always)| planned(asked, always))
                .collect();
            AlwaysOffer::of_card(&calls)
        };
        assert_eq!(card(&[]), Never);
        assert_eq!(card(&[(true, Tool)]), Tool);
        assert_eq!(card(&[(true, Value)]), Value);
        assert_eq!(card(&[(true, Value), (true, Value)]), Value);
        // A whole tool beside a precise value: the button could not say both.
        assert_eq!(card(&[(true, Tool), (true, Value)]), Never);
        assert_eq!(card(&[(true, Value), (true, Tool)]), Never);
        assert_eq!(card(&[(true, Value), (true, Never)]), Never);
        assert_eq!(card(&[(true, Never), (true, Value)]), Never);
        // A call that runs without validation does not count.
        assert_eq!(card(&[(true, Value), (false, Never)]), Value);
    }

    /// After text from outside, no lasting rule: it may have chosen the
    /// value (ADR-0030).
    #[test]
    fn a_card_after_untrusted_text_never_offers_always() {
        let plan = |sources: Vec<String>| ToolPlan {
            id: PlanId::new("p1"),
            calls: vec![planned(true, AlwaysOffer::Value)],
            announcement: String::new(),
            untrusted_sources: sources,
        };
        assert_eq!(
            PermissionRequest::new(plan(Vec::new())).always,
            AlwaysOffer::Value
        );
        let after_a_mail = PermissionRequest::new(plan(vec!["mail.read".into()]));
        assert_eq!(after_a_mail.always, AlwaysOffer::Never);
    }

    #[test]
    fn a_rule_needs_a_pattern_that_is_not_blank() {
        let blank_pattern = PermissionRule {
            tool: "files.delete".into(),
            argument: Some("/path".into()),
            pattern: Some("  ".into()),
            effect: Decision::Allow,
        };
        assert_eq!(
            blank_pattern.check(None),
            Err(RuleError::Incomplete("files.delete".into()))
        );
        let blank_argument = PermissionRule {
            tool: "files.delete".into(),
            argument: Some(String::new()),
            pattern: Some("x".into()),
            effect: Decision::Allow,
        };
        assert!(matches!(
            blank_argument.check(None),
            Err(RuleError::BadPointer(_))
        ));
    }

    /// « Demander » is a whole tool's permission (ADR-0084).
    #[test]
    fn an_ask_rule_covers_a_whole_tool_only() {
        let whole = PermissionRule {
            tool: "files.write".into(),
            argument: None,
            pattern: None,
            effect: Decision::Ask,
        };
        assert_eq!(whole.check(None), Ok(()));
        let on_a_value = PermissionRule {
            argument: Some("/path".into()),
            pattern: Some("/home/me/*".into()),
            ..whole
        };
        assert_eq!(
            on_a_value.check(None),
            Err(RuleError::AskValue("files.write".into()))
        );
    }

    #[test]
    fn a_refused_rule_says_what_to_fix() {
        assert_eq!(
            RuleError::AskValue("files.write".into()).to_string(),
            "rule for files.write: an ask rule covers a whole tool"
        );
        assert_eq!(
            RuleError::Incomplete("files.delete".into()).to_string(),
            "rule for files.delete: argument and pattern go together"
        );
        assert_eq!(
            RuleError::BadPointer("files.delete".into()).to_string(),
            "rule for files.delete: the argument must be a JSON pointer"
        );
        assert_eq!(
            RuleError::WholeConfirmedTool("mail.send".into()).to_string(),
            "mail.send asks for confirmation: allow one precise value, not the whole tool"
        );
    }
}
