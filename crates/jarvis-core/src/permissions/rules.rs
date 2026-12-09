//! The rules of `permissions.toml` (spec §6.6): matching a call (ADR-0007,
//! ADR-0010). What « always allow » adds is in `always`.

use std::borrow::Cow;

use globset::{GlobBuilder, GlobMatcher};
use jarvis_protocol::{Decision, PermissionRule, ToolCall, ToolPolicy};
use serde_json::Value;
use unicode_normalization::{UnicodeNormalization, is_nfc};

/// The rules of the settings, each glob compiled once, when the settings
/// change: matching a call compiles nothing.
#[derive(Debug, Clone, Default)]
pub(super) struct Rules(Vec<(PermissionRule, Option<GlobMatcher>)>);

impl Rules {
    /// Compiles `rules`.
    ///
    /// # Errors
    ///
    /// Why, for the first rule that could never match (its argument not a
    /// JSON pointer, only one of argument and pattern, a blank pattern), that
    /// names no tool or asks, or
    /// whose pattern is not a valid glob: it is refused, not kept as a rule
    /// that silently matches nothing (JAR-197).
    pub(super) fn compile(rules: &[PermissionRule]) -> Result<Self, String> {
        rules
            .iter()
            .map(|rule| Ok((rule.clone(), matcher(rule)?)))
            .collect::<Result<_, String>>()
            .map(Self)
    }

    /// Adds `rule`, compiled.
    ///
    /// # Errors
    ///
    /// Why, as for [`compile`](Self::compile).
    pub(super) fn push(&mut self, rule: PermissionRule) -> Result<(), String> {
        let glob = matcher(&rule)?;
        self.0.push((rule, glob));
        Ok(())
    }

    /// The effect of the rules matching `call`, `None` when none does. A
    /// `deny` rule wins over an `allow` one. A rule its tool's `policy`
    /// refuses (`PermissionRule::check`: « always allow » on a whole tool
    /// that asks for confirmation) counts for nothing: the call is asked.
    /// It is checked here, at each call, because a rule can be read from
    /// `permissions.toml` before its plugin, and so its policy, is known.
    pub(super) fn effect(&self, call: &ToolCall, policy: &ToolPolicy) -> Option<Decision> {
        self.0
            .iter()
            .filter(|(rule, glob)| {
                matches(rule, glob.as_ref(), call) && rule.check(Some(policy)).is_ok()
            })
            .map(|(rule, _)| rule.effect)
            .max_by_key(|effect| *effect == Decision::Deny)
    }
}

/// The compiled glob of `rule`, `None` for a rule on a whole tool, once the
/// rule's shape is checked. Without its tool's policy, which may not be
/// known yet: whether a whole tool may be allowed is checked at each call. `*`
/// stays within one folder; `**` crosses folders. A `deny` rule ignores
/// case, as Windows and macOS do, so `C:\SECRET` does not escape a rule on
/// `C:\Secret`, and compares in NFC, as macOS takes an accent composed or
/// not for one name (JAR-122); an `allow` rule keeps both, so a spelling it
/// does not match is asked rather than allowed.
fn matcher(rule: &PermissionRule) -> Result<Option<GlobMatcher>, String> {
    // These messages are logged and shown at start: the tool alone names the
    // rule, never its argument or pattern, a path or an address.
    rule.check(None).map_err(|err| err.to_string())?;
    rule.pattern
        .as_deref()
        .map(|pattern| {
            GlobBuilder::new(&spelling(rule, pattern))
                .literal_separator(true)
                .case_insensitive(rule.effect == Decision::Deny)
                .build()
                .map(|glob| glob.compile_matcher())
                // `globset`'s error quotes the pattern.
                .map_err(|_quotes_it| format!("rule for {}: invalid glob", rule.tool))
        })
        .transpose()
}

/// Whether `rule` applies to `call`: same tool, and the argument it names,
/// if it names one, as [`applies_to`] reads it. An argument the call leaves
/// out holds nothing a rule applies to.
fn matches(rule: &PermissionRule, glob: Option<&GlobMatcher>, call: &ToolCall) -> bool {
    if rule.tool != call.tool {
        return false;
    }
    match (&rule.argument, glob) {
        (None, None) => true,
        (Some(argument), Some(glob)) => call
            .arguments
            .pointer(argument)
            .is_some_and(|value| applies_to(rule, glob, value)),
        // Never compiled: an incomplete rule is refused before.
        _ => false,
    }
}

/// Whether `rule`, of glob `glob`, applies to the argument `value`. An
/// `allow` rule applies to a string its glob matches, and to nothing else. A
/// `deny` rule fails closed (JAR-215, ADR-0058): it also reads a list element
/// by element, and applies unless everything it reads is a string its glob
/// does not match.
fn applies_to(rule: &PermissionRule, glob: &GlobMatcher, value: &Value) -> bool {
    let named = |text: &str| glob.is_match(spelling(rule, text).as_ref());
    if rule.effect != Decision::Deny {
        return value.as_str().is_some_and(named);
    }
    // A number, a bool, `null`, an object or a list in a list: not a string,
    // so never read as one the rule does not name.
    let denied = |value: &Value| value.as_str().is_none_or(named);
    match value {
        Value::Array(items) => items.iter().any(denied),
        value => denied(value),
    }
}

/// `text` as `rule` compares it: in NFC for a `deny` rule, as it is for an
/// `allow` one (see [`matcher`]).
fn spelling<'a>(rule: &PermissionRule, text: &'a str) -> Cow<'a, str> {
    if rule.effect == Decision::Deny && !is_nfc(text) {
        Cow::Owned(text.nfc().collect())
    } else {
        Cow::Borrowed(text)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use jarvis_protocol::{PermissionReason, PluginId, ToolCallId};
    use serde_json::{Value, json};

    use super::*;

    pub(in crate::permissions) fn call(tool: &str, arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.files"),
            tool: tool.to_owned(),
            arguments,
            decision: None,
            summary: None,
            label: None,
        }
    }

    fn rule(
        tool: &str,
        argument: Option<&str>,
        pattern: Option<&str>,
        effect: Decision,
    ) -> PermissionRule {
        PermissionRule {
            tool: tool.to_owned(),
            argument: argument.map(str::to_owned),
            pattern: pattern.map(str::to_owned),
            effect,
        }
    }

    pub(in crate::permissions) fn policy(
        confirm: Option<PermissionReason>,
        paths: &[&str],
    ) -> ToolPolicy {
        ToolPolicy {
            name: "files.delete".to_owned(),
            confirm,
            confirm_when: None,
            read_only: false,
            summary: None,
            paths: paths.iter().map(|path| (*path).to_owned()).collect(),
            always_allow_by: None,
            untrusted_output: false,
            label: None,
        }
    }

    pub(in crate::permissions) fn effect(
        rules: &[PermissionRule],
        call: &ToolCall,
    ) -> Option<Decision> {
        let policy = policy(None, &["/path"]);
        Rules::compile(rules).unwrap().effect(call, &policy)
    }

    #[test]
    fn a_pattern_stays_within_its_folder() {
        let rules = [rule(
            "files.delete",
            Some("/path"),
            Some("/home/me/drafts/*"),
            Decision::Allow,
        )];
        let inside = call("files.delete", json!({ "path": "/home/me/drafts/a.txt" }));
        let below = call(
            "files.delete",
            json!({ "path": "/home/me/drafts/old/a.txt" }),
        );
        let other_tool = call("files.write", json!({ "path": "/home/me/drafts/a.txt" }));
        assert_eq!(effect(&rules, &inside), Some(Decision::Allow));
        assert_eq!(effect(&rules, &below), None);
        assert_eq!(effect(&rules, &other_tool), None);
    }

    #[test]
    fn an_allow_on_a_whole_confirmed_tool_counts_for_nothing() {
        let rules = Rules::compile(&[rule("files.delete", None, None, Decision::Allow)]).unwrap();
        let any = call("files.delete", json!({ "path": "/home/me/a.txt" }));
        let confirmed = policy(Some(PermissionReason::DeleteFile), &["/path"]);
        assert_eq!(rules.effect(&any, &confirmed), None);
        // A tool asked only by the validation mode may be allowed whole.
        let unconfirmed = policy(None, &["/path"]);
        assert_eq!(rules.effect(&any, &unconfirmed), Some(Decision::Allow));
    }

    #[test]
    fn a_deny_rule_wins() {
        let rules = [
            rule("files.delete", None, None, Decision::Allow),
            rule(
                "files.delete",
                Some("/path"),
                Some("/home/me/keep/**"),
                Decision::Deny,
            ),
        ];
        let kept = call("files.delete", json!({ "path": "/home/me/keep/x/a.txt" }));
        assert_eq!(effect(&rules, &kept), Some(Decision::Deny));
    }

    #[test]
    fn a_deny_rule_ignores_case_and_an_allow_rule_keeps_it() {
        let deny = [rule(
            "files.delete",
            Some("/path"),
            Some("/home/me/keep/**"),
            Decision::Deny,
        )];
        let allow = [rule(
            "files.delete",
            Some("/path"),
            Some("/home/me/drafts/*"),
            Decision::Allow,
        )];
        let shouted = call("files.delete", json!({ "path": "/HOME/me/Keep/a.txt" }));
        assert_eq!(effect(&deny, &shouted), Some(Decision::Deny));
        // Not matched: the call is asked, never allowed by mistake.
        let other_case = call("files.delete", json!({ "path": "/home/me/DRAFTS/a.txt" }));
        assert_eq!(effect(&allow, &other_case), None);
    }

    #[test]
    fn a_deny_rule_matches_an_accent_composed_or_not_and_an_allow_rule_does_not() {
        // « é » as one character (U+00E9, NFC) or as « e » and a combining
        // acute accent (U+0301, NFD): macOS takes both for one name.
        let (composed, decomposed) = ("/home/me/Caf\u{e9}", "/home/me/Cafe\u{301}");
        for (pattern, path) in [(composed, decomposed), (decomposed, composed)] {
            let deny = [rule(
                "files.delete",
                Some("/path"),
                Some(&format!("{pattern}/**")),
                Decision::Deny,
            )];
            let other = call("files.delete", json!({ "path": format!("{path}/a.txt") }));
            assert_eq!(effect(&deny, &other), Some(Decision::Deny), "{path:?}");
        }
        // Not matched: the call is asked, never allowed by mistake.
        let allow = [rule(
            "files.delete",
            Some("/path"),
            Some(&format!("{composed}/*")),
            Decision::Allow,
        )];
        let other = call(
            "files.delete",
            json!({ "path": format!("{decomposed}/a.txt") }),
        );
        assert_eq!(effect(&allow, &other), None);
    }

    #[test]
    fn a_bad_pattern_or_a_rule_that_never_matches_is_refused() {
        let bad = rule(
            "files.delete",
            Some("/path"),
            Some("[unclosed"),
            Decision::Allow,
        );
        let err = Rules::compile(&[bad]).unwrap_err();
        assert!(err.contains("files.delete"), "{err}");
        // A rule that could never match is refused too, and never added.
        let incomplete = rule("files.delete", Some("/path"), None, Decision::Deny);
        assert!(Rules::compile(std::slice::from_ref(&incomplete)).is_err());
        assert!(Rules::default().push(incomplete).is_err());
    }

    /// A rule on the recipients of a mail, denying or allowing one domain.
    fn on_recipients(effect: Decision) -> [PermissionRule; 1] {
        [rule("mail.send", Some("/to"), Some("*@x.fr"), effect)]
    }

    fn send(to: &Value) -> ToolCall {
        call("mail.send", json!({ "to": to }))
    }

    #[test]
    fn a_deny_rule_reads_each_element_of_a_list() {
        let deny = on_recipients(Decision::Deny);
        for to in [
            json!(["a@x.fr"]),
            json!(["b@y.fr", "a@x.fr"]),
            json!(["a@x.fr", "b@y.fr"]),
            // Compared as a single string is: whatever its case.
            json!(["b@y.fr", "A@X.FR"]),
        ] {
            assert_eq!(effect(&deny, &send(&to)), Some(Decision::Deny), "{to}");
        }
        for to in [json!(["b@y.fr", "c@z.fr"]), json!([])] {
            assert_eq!(effect(&deny, &send(&to)), None, "{to}");
        }
    }

    #[test]
    fn a_deny_rule_refuses_a_value_it_cannot_read() {
        let deny = on_recipients(Decision::Deny);
        for to in [
            json!(3),
            json!(true),
            json!(null),
            json!({ "address": "b@y.fr" }),
            json!(["b@y.fr", 3]),
            json!(["b@y.fr", false]),
            json!([null]),
            json!([{ "address": "b@y.fr" }]),
            // A list in a list is not an element the rule reads.
            json!([["b@y.fr"]]),
        ] {
            assert_eq!(effect(&deny, &send(&to)), Some(Decision::Deny), "{to}");
        }
        // Another tool is not the rule's, and an argument left out holds
        // nothing to read.
        let other = call("mail.draft", json!({ "to": 3 }));
        assert_eq!(effect(&deny, &other), None);
        let left_out = call("mail.send", json!({ "body": "Bonjour" }));
        assert_eq!(effect(&deny, &left_out), None);
    }

    #[test]
    fn an_allow_rule_matches_only_a_string_argument() {
        let allow = on_recipients(Decision::Allow);
        assert_eq!(
            effect(&allow, &send(&json!("a@x.fr"))),
            Some(Decision::Allow)
        );
        for to in [
            json!(3),
            json!(true),
            json!(null),
            json!({ "address": "a@x.fr" }),
            json!([]),
            json!(["a@x.fr"]),
            json!(["a@x.fr", "b@y.fr"]),
            json!(["b@y.fr", "a@x.fr"]),
            json!(["a@x.fr", 3]),
        ] {
            assert_eq!(effect(&allow, &send(&to)), None, "{to}");
        }
    }

    #[test]
    fn a_rule_reads_an_argument_inside_an_array() {
        let rules = [rule(
            "files.delete",
            Some("/paths/0"),
            Some("/home/me/*"),
            Decision::Allow,
        )];
        let inside = call(
            "files.delete",
            json!({ "paths": ["/home/me/a.txt", "/other"] }),
        );
        assert_eq!(effect(&rules, &inside), Some(Decision::Allow));
    }
}
