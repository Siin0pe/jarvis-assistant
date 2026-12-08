//! The rules of `permissions.toml` (spec §6.6): matching a call, and the
//! precise rule an « always allow » answer adds (ADR-0007, ADR-0010).

use std::borrow::Cow;

use globset::{GlobBuilder, GlobMatcher};
use jarvis_protocol::{Decision, PermissionReason, PermissionRule, ToolCall, ToolPolicy};
use unicode_normalization::{UnicodeNormalization, is_nfc};

use crate::settings_tool;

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
    /// JSON pointer, only one of argument and pattern, a blank pattern) or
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
    // The rule is named by what it holds: a tool may have many.
    rule.check(None).map_err(|err| {
        format!(
            "{err} (argument {:?}, pattern {:?})",
            rule.argument, rule.pattern
        )
    })?;
    rule.pattern
        .as_deref()
        .map(|pattern| {
            GlobBuilder::new(&spelling(rule, pattern))
                .literal_separator(true)
                .case_insensitive(rule.effect == Decision::Deny)
                .build()
                .map(|glob| glob.compile_matcher())
                .map_err(|err| format!("rule for {}: {err}", rule.tool))
        })
        .transpose()
}

/// Whether `rule` applies to `call`: same tool, and the argument it names,
/// a string, matches its glob.
fn matches(rule: &PermissionRule, glob: Option<&GlobMatcher>, call: &ToolCall) -> bool {
    if rule.tool != call.tool {
        return false;
    }
    match (&rule.argument, glob) {
        (None, None) => true,
        (Some(argument), Some(glob)) => call
            .arguments
            .pointer(argument)
            .and_then(|value| value.as_str())
            .is_some_and(|value| glob.is_match(spelling(rule, value).as_ref())),
        // Never compiled: an incomplete rule is refused before.
        _ => false,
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

/// The rule « always allow » adds for `call` (its arguments canonical).
///
/// For a tool that asks for confirmation, one precise value: the argument
/// its manifest names (`alwaysAllowBy`, a mail's recipient), else its first
/// path argument, else its `confirmWhen` argument, when that value is a
/// string (ADR-0007, ADR-0028). `None` when the tool names no such argument,
/// and for a system command: the answer then counts once, never for the
/// whole tool. For a tool asked only by the validation mode, the whole tool,
/// except `settings.set`, which keeps one setting (JAR-192): « toujours »
/// for the theme must not allow the microphone or the shortcuts.
pub(super) fn always_allow(call: &ToolCall, policy: &ToolPolicy) -> Option<PermissionRule> {
    if policy.confirm == Some(PermissionReason::SystemCommand) {
        return None;
    }
    if policy.confirm.is_none() && !settings_tool::is_set(call) {
        return Some(PermissionRule {
            tool: call.tool.clone(),
            argument: None,
            pattern: None,
            effect: Decision::Allow,
        });
    }
    let argument = policy
        .always_allow_by
        .as_ref()
        .or(policy.paths.first())
        .or(policy.confirm_when.as_ref())?;
    // A blank value would make a rule refused at the next start.
    let value = call
        .arguments
        .pointer(argument)?
        .as_str()
        .filter(|value| !value.trim().is_empty())?;
    Some(PermissionRule {
        tool: call.tool.clone(),
        argument: Some(argument.clone()),
        pattern: Some(literal(value)),
        effect: Decision::Allow,
    })
}

/// The glob that matches `value` and nothing else (on Windows, where `\` and
/// `/` are one separator, either spelling of it). `globset::escape` leaves
/// `\` alone, which the glob reads as an escape wherever it is not a
/// separator (JAR-209): there it goes in a class of its own, as `escape`
/// writes the other glob characters, so the settings screen reads it back.
fn literal(value: &str) -> String {
    let escaped = globset::escape(value);
    if std::path::is_separator('\\') {
        escaped
    } else {
        // `escape` adds no `\`: every one left is the value's.
        escaped.replace('\\', r"[\]")
    }
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{PermissionReason, PluginId, ToolCallId};
    use serde_json::{Value, json};

    use super::*;

    fn call(tool: &str, arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.files"),
            tool: tool.to_owned(),
            arguments,
            decision: None,
            summary: None,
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

    fn policy(confirm: Option<PermissionReason>, paths: &[&str]) -> ToolPolicy {
        ToolPolicy {
            name: "files.delete".to_owned(),
            confirm,
            confirm_when: None,
            read_only: false,
            summary: None,
            paths: paths.iter().map(|path| (*path).to_owned()).collect(),
            always_allow_by: None,
            untrusted_output: false,
        }
    }

    fn effect(rules: &[PermissionRule], call: &ToolCall) -> Option<Decision> {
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

    #[test]
    fn a_blank_value_is_never_kept_for_always() {
        // The rule would be refused at the next start: not offered at all.
        let confirmed = policy(Some(PermissionReason::DeleteFile), &["/path"]);
        for blank in ["", "  "] {
            let delete = call("files.delete", json!({ "path": blank }));
            assert_eq!(always_allow(&delete, &confirmed), None, "{blank:?}");
        }
    }

    #[test]
    fn always_allow_names_one_precise_value() {
        let delete = call("files.delete", json!({ "path": "/home/me/d[1]*.txt" }));
        let confirmed = policy(Some(PermissionReason::DeleteFile), &["/path"]);
        let added = always_allow(&delete, &confirmed).unwrap();
        assert_eq!(added.argument.as_deref(), Some("/path"));
        // The value is escaped: it matches that file and no other.
        assert_eq!(
            effect(std::slice::from_ref(&added), &delete),
            Some(Decision::Allow)
        );
        let other = call("files.delete", json!({ "path": "/home/me/d1x.txt" }));
        assert_eq!(effect(&[added], &other), None);
    }

    /// What « toujours » on the deletion of `value` then does with `other`.
    fn allowed_after_always(value: &str, other: &str) -> Option<Decision> {
        let confirmed = policy(Some(PermissionReason::DeleteFile), &["/path"]);
        let delete = |path: &str| call("files.delete", json!({ "path": path }));
        let added = always_allow(&delete(value), &confirmed).unwrap();
        effect(&[added], &delete(other))
    }

    #[test]
    fn always_allow_keeps_a_backslash_as_part_of_the_value() {
        // JAR-209: outside Windows a bare `\` escapes what follows, so the
        // rule matched `ab` and not the file approved.
        for (value, other) in [
            (r"/home/me/a\b", "/home/me/ab"),
            (r"/home/me/a\*", "/home/me/ax"),
            (r"/home/me/a\[b]", "/home/me/a[b]"),
            (r"/home/me/end\", "/home/me/end"),
            (r"/home/me/a\\b", r"/home/me/a\b"),
        ] {
            assert_eq!(
                allowed_after_always(value, value),
                Some(Decision::Allow),
                "{value}"
            );
            assert_eq!(allowed_after_always(value, other), None, "{value} {other}");
        }
    }

    /// `value` as the file system reads it: Windows takes `\` and `/` for one
    /// separator, so a rule on one spelling covers the other there.
    fn same_file(value: &str) -> String {
        if std::path::is_separator('\\') {
            value.replace('\\', "/")
        } else {
            value.to_owned()
        }
    }

    proptest::proptest! {
        #[test]
        fn always_allow_matches_the_approved_value_and_no_other(
            value in r"[ab/\\*?\[\]{},!.é -]{1,8}",
            other in r"[ab/\\*?\[\]{},!.é -]{0,8}",
        ) {
            proptest::prop_assume!(!value.trim().is_empty());
            proptest::prop_assert_eq!(allowed_after_always(&value, &value), Some(Decision::Allow));
            // A value drawn apart is rarely close: also try each one
            // character short of the approved value, or one longer.
            let mut others = vec![other];
            for (at, c) in value.char_indices() {
                let (head, tail) = (&value[..at], &value[at + c.len_utf8()..]);
                others.push(format!("{head}{tail}"));
                others.push(format!("{head}{c}{c}{tail}"));
                others.push(format!(r"{head}\{c}{tail}"));
            }
            for other in others {
                let expected = (same_file(&value) == same_file(&other)).then_some(Decision::Allow);
                proptest::prop_assert_eq!(allowed_after_always(&value, &other), expected, "{:?}", other);
            }
        }
    }

    #[test]
    fn a_confirmed_tool_without_a_key_argument_is_never_allowed_whole() {
        let command = call("system.run", json!({ "command": "shutdown" }));
        let confirmed = policy(Some(PermissionReason::SystemCommand), &[]);
        assert_eq!(always_allow(&command, &confirmed), None);
        // A tool asked only by the validation mode: the whole tool.
        let whole = always_allow(&command, &policy(None, &[])).unwrap();
        assert_eq!((whole.argument, whole.pattern), (None, None));
    }

    #[test]
    fn always_allow_keeps_a_mails_recipient() {
        let mail = call(
            "mail.send",
            json!({ "to": "paul@example.org", "body": "Bonjour" }),
        );
        let send = ToolPolicy {
            always_allow_by: Some("/to".to_owned()),
            ..policy(Some(PermissionReason::SendMail), &[])
        };
        let added = always_allow(&mail, &send).unwrap();
        assert_eq!(added.argument.as_deref(), Some("/to"));
        assert_eq!(added.pattern.as_deref(), Some("paul@example.org"));
    }

    #[test]
    fn a_system_command_is_never_allowed_for_good() {
        // Even when its manifest names an argument to keep.
        let command = call("system.run", json!({ "command": "shutdown" }));
        let run = ToolPolicy {
            always_allow_by: Some("/command".to_owned()),
            ..policy(Some(PermissionReason::SystemCommand), &["/command"])
        };
        assert_eq!(always_allow(&command, &run), None);
    }

    #[test]
    fn a_pattern_rule_matches_only_a_string_argument() {
        let rules = [rule(
            "files.delete",
            Some("/path"),
            Some("/home/me/*"),
            Decision::Allow,
        )];
        let number = call("files.delete", json!({ "path": 3 }));
        let array = call("files.delete", json!({ "path": ["/home/me/a.txt"] }));
        assert_eq!(effect(&rules, &number), None);
        assert_eq!(effect(&rules, &array), None);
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

    #[test]
    fn always_allow_falls_back_on_what_makes_the_tool_ask() {
        let invite = call(
            "agenda.create",
            json!({ "title": "réunion", "with": "paul@example.org" }),
        );
        let create = ToolPolicy {
            confirm: Some(PermissionReason::Invite),
            confirm_when: Some("/with".to_owned()),
            ..policy(Some(PermissionReason::Invite), &[])
        };
        let added = always_allow(&invite, &create).unwrap();
        assert_eq!(added.argument.as_deref(), Some("/with"));
        assert_eq!(added.pattern.as_deref(), Some("paul@example.org"));
    }

    #[test]
    fn a_confirmed_tool_with_no_value_to_keep_is_kept_once() {
        let invite = call("agenda.create", json!({ "title": "réunion" }));
        let create = ToolPolicy {
            confirm: Some(PermissionReason::Invite),
            confirm_when: Some("/with".to_owned()),
            ..policy(Some(PermissionReason::Invite), &[])
        };
        assert_eq!(always_allow(&invite, &create), None);
    }

    #[test]
    fn always_allow_keeps_one_setting_never_the_whole_settings_tool() {
        let mut change = call("settings.set", json!({ "key": "theme", "value": "light" }));
        change.plugin_id = PluginId::new(jarvis_protocol::CORE_PLUGIN);
        let added = always_allow(
            &change,
            &crate::permissions::assess::core_policy("settings.set"),
        )
        .unwrap();
        assert_eq!(added.argument.as_deref(), Some("/key"));
        assert_eq!(added.pattern.as_deref(), Some("theme"));
    }
}
