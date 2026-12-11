//! What « toujours » adds to `permissions.toml`: a rule on one precise value,
//! or on a whole tool the validation mode alone asks about.

use jarvis_protocol::{Decision, PermissionReason, PermissionRule, ToolCall, ToolPolicy};

use super::untrusted;
use crate::settings_tool;

/// The rule « always allow » adds for `call` (its arguments canonical).
///
/// For a tool that asks for confirmation, one precise value: the argument
/// its manifest names (`alwaysAllowBy`, a mail's recipient), else its first
/// path argument, else its `confirmWhen` argument, when that value is a
/// string (ADR-0007, ADR-0028). `None` when the tool names no such argument,
/// and for a system command: the answer then counts once, never for the
/// whole tool. For a tool asked only by the validation mode, the whole tool,
/// except `settings.set`, which keeps one setting (JAR-192): « toujours »
/// for the theme must not allow the microphone or the shortcuts. Nothing for
/// `memory.remember` (JAR-177): each preference is the user's words, and a
/// card asked after text from outside (ADR-0030) is asked again next time.
/// Nothing for `plugins.enable` either (JAR-176): « toujours » would let the
/// model turn any plugin on.
pub(super) fn always_allow(call: &ToolCall, policy: &ToolPolicy) -> Option<PermissionRule> {
    if policy.confirm == Some(PermissionReason::SystemCommand) {
        return None;
    }
    if untrusted::asked_once(call) {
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
    use jarvis_protocol::{PermissionReason, PluginId};
    use serde_json::json;

    use super::*;
    use crate::permissions::rules::tests::{call, effect, policy};

    #[test]
    fn a_remembered_preference_is_never_allowed_for_good() {
        let mut remember = call("memory.remember", json!({ "text": "sois bref" }));
        remember.plugin_id = PluginId::new(jarvis_protocol::CORE_PLUGIN);
        let policy =
            crate::permissions::assess::core_policy("memory.remember").expect("a core tool");
        assert_eq!(always_allow(&remember, &policy), None);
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
            &crate::permissions::assess::core_policy("settings.set").expect("a core tool"),
        )
        .unwrap();
        assert_eq!(added.argument.as_deref(), Some("/key"));
        assert_eq!(added.pattern.as_deref(), Some("theme"));
    }
}
