//! The rules of `permissions.toml` (spec §6.6): each tool's permission
//! (ADR-0007, ADR-0084). What « always allow » adds is in `always`.

use jarvis_protocol::{Decision, PermissionRule, RuleError, ToolCall};

/// The rules of the settings, each one checked.
#[derive(Debug, Clone, Default)]
pub(super) struct Rules(Vec<PermissionRule>);

impl Rules {
    /// Checks `rules`.
    ///
    /// # Errors
    ///
    /// Why, for the first rule that names no tool: it is refused, not kept as
    /// a rule that silently matches nothing.
    pub(super) fn new(rules: &[PermissionRule]) -> Result<Self, RuleError> {
        rules.iter().try_for_each(PermissionRule::check)?;
        Ok(Self(rules.to_vec())) // the gate keeps the settings as sent
    }

    /// Adds `rule`, checked.
    ///
    /// # Errors
    ///
    /// Why, as for [`new`](Self::new).
    pub(super) fn push(&mut self, rule: PermissionRule) -> Result<(), RuleError> {
        rule.check()?;
        self.0.push(rule);
        Ok(())
    }

    /// Removes the rules of `tools`, a removed connection's (ADR-0177):
    /// `true` when one of them named one of `tools`.
    pub(super) fn forget(&mut self, tools: &[String]) -> bool {
        let before = self.0.len();
        self.0.retain(|rule| !tools.contains(&rule.tool));
        self.0.len() != before
    }

    /// The effect of the rules of the tool `call` names, `None` when it has
    /// none. A `deny` rule wins over an `ask` one, which wins over an `allow`
    /// one: « Demander » asks every time (ADR-0084).
    pub(super) fn effect(&self, call: &ToolCall) -> Option<Decision> {
        self.0
            .iter()
            .filter(|rule| rule.tool == call.tool)
            .map(|rule| rule.effect)
            .max_by_key(|effect| strength(*effect))
    }

    /// Whether a rule refuses every call of `tool`: « Jamais » in the
    /// settings (ADR-0084).
    pub(super) fn refuses_tool(&self, tool: &str) -> bool {
        self.has(tool, Decision::Deny)
    }

    /// Whether a rule allows every call of `tool`: « Toujours » in
    /// « Fonctions » (ADR-0084, ADR-0151).
    pub(super) fn allows_whole_tool(&self, tool: &str) -> bool {
        self.has(tool, Decision::Allow)
    }

    fn has(&self, tool: &str, effect: Decision) -> bool {
        self.0
            .iter()
            .any(|rule| rule.tool == tool && rule.effect == effect)
    }
}

/// How strongly `effect` holds against another rule of the same tool: `deny`,
/// then `ask`, then `allow`.
const fn strength(effect: Decision) -> u8 {
    match effect {
        Decision::Allow => 0,
        Decision::Ask => 1,
        Decision::Deny => 2,
    }
}

#[cfg(test)]
pub(super) mod tests;
