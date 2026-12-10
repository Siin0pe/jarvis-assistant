//! The tests of the rules.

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
        shallow: false,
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
    let said = "rule for files.delete: argument and pattern go together";
    assert_eq!(
        Rules::compile(std::slice::from_ref(&incomplete)).unwrap_err(),
        said
    );
    assert_eq!(Rules::default().push(incomplete).unwrap_err(), said);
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

/// A rule on one field below an argument, as `/message/to`.
fn below(pointer: &str, effect: Decision) -> [PermissionRule; 1] {
    [rule("mail.send", Some(pointer), Some("*@x.fr"), effect)]
}

#[test]
fn a_deny_rule_reads_a_field_of_every_element_of_a_list() {
    let deny = below("/attendees/email", Decision::Deny);
    let invite = |attendees: Value| call("mail.send", json!({ "attendees": attendees }));
    for attendees in [
        json!([{ "email": "a@x.fr" }]),
        json!([{ "email": "b@y.fr" }, { "email": "A@X.FR" }]),
        json!([{ "name": "B" }, { "email": ["b@y.fr", "a@x.fr"] }]),
        // One it cannot follow: not an object, or a list in a list.
        json!([{ "email": "b@y.fr" }, "a@x.fr"]),
        json!([null]),
        json!([[{ "email": "b@y.fr" }]]),
    ] {
        let got = effect(&deny, &invite(attendees.clone()));
        assert_eq!(got, Some(Decision::Deny), "{attendees}");
    }
    for attendees in [
        json!([]),
        json!([{ "email": "b@y.fr" }, { "name": "C" }]),
        // A single object where a list may be: read as it is.
        json!({ "email": "b@y.fr" }),
    ] {
        assert_eq!(
            effect(&deny, &invite(attendees.clone())),
            None,
            "{attendees}"
        );
    }
}

#[test]
fn a_deny_rule_refuses_a_pointer_it_cannot_follow() {
    let deny = below("/message/to", Decision::Deny);
    let send = |arguments: Value| call("mail.send", arguments);
    for arguments in [
        json!({ "message": "a@x.fr" }),
        json!({ "message": 3 }),
        json!({ "message": false }),
        json!({ "message": null }),
        json!({ "message": [{ "to": "a@x.fr" }] }),
        json!({ "message": ["b@y.fr"] }),
        // The arguments themselves are not an object.
        json!("a@x.fr"),
    ] {
        let got = effect(&deny, &send(arguments.clone()));
        assert_eq!(got, Some(Decision::Deny), "{arguments}");
    }
    // Left out, at any depth: nothing to read.
    for arguments in [
        json!({}),
        json!({ "message": {} }),
        json!({ "message": { "body": "Bonjour" } }),
        json!({ "message": { "to": "b@y.fr" } }),
    ] {
        assert_eq!(effect(&deny, &send(arguments.clone())), None, "{arguments}");
    }
}

#[test]
fn a_deny_rule_follows_an_index_and_an_escaped_name() {
    let second = below("/to/1", Decision::Deny);
    let to = |value: Value| send(&value);
    assert_eq!(
        effect(&second, &to(json!(["b@y.fr", "a@x.fr"]))),
        Some(Decision::Deny)
    );
    // Another element, or none at that index, is not the rule's.
    assert_eq!(effect(&second, &to(json!(["a@x.fr", "b@y.fr"]))), None);
    assert_eq!(effect(&second, &to(json!(["a@x.fr"]))), None);
    // `~1` is `/` and `~0` is `~` (RFC 6901).
    let escaped = below("/a~1b~0c/to", Decision::Deny);
    let named = call("mail.send", json!({ "a/b~c": { "to": "a@x.fr" } }));
    assert_eq!(effect(&escaped, &named), Some(Decision::Deny));
}

#[test]
fn an_allow_rule_follows_no_list_by_name() {
    let allow = below("/attendees/email", Decision::Allow);
    let invite = call("mail.send", json!({ "attendees": [{ "email": "a@x.fr" }] }));
    assert_eq!(effect(&allow, &invite), None);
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
