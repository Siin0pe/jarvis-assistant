//! The tests of the rules.

use jarvis_protocol::{PluginId, ToolCallId};
use serde_json::{Value, json};

use super::{Decision, PermissionRule, RuleError, Rules, ToolCall};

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

fn rule(tool: &str, effect: Decision) -> PermissionRule {
    PermissionRule {
        tool: tool.to_owned(),
        effect,
    }
}

fn effect(rules: &[PermissionRule], call: &ToolCall) -> Option<Decision> {
    Rules::new(rules).unwrap().effect(call)
}

#[test]
fn a_rule_covers_every_call_of_its_tool_and_no_other_tool() {
    let rules = [rule("files.delete", Decision::Allow)];
    let any = call("files.delete", json!({ "path": "/home/me/a.txt" }));
    let other = call("files.write", json!({ "path": "/home/me/a.txt" }));
    assert_eq!(effect(&rules, &any), Some(Decision::Allow));
    assert_eq!(effect(&rules, &other), None);
}

#[test]
fn a_deny_rule_wins_over_ask_and_ask_over_allow() {
    let delete = call("files.delete", json!({}));
    let [allow, ask, deny] =
        [Decision::Allow, Decision::Ask, Decision::Deny].map(|effect| rule("files.delete", effect));
    for (rules, expected) in [
        ([allow.clone(), deny.clone()], Decision::Deny),
        ([deny, ask.clone()], Decision::Deny),
        ([ask, allow], Decision::Ask),
    ] {
        assert_eq!(effect(&rules, &delete), Some(expected), "{rules:?}");
    }
}

#[test]
fn only_a_deny_refuses_the_tool_and_only_an_allow_allows_it() {
    for (effect, refuses, allows) in [
        (Decision::Deny, true, false),
        (Decision::Allow, false, true),
        (Decision::Ask, false, false),
    ] {
        let rules = Rules::new(&[rule("files.delete", effect)]).unwrap();
        assert_eq!(rules.refuses_tool("files.delete"), refuses, "{effect:?}");
        assert_eq!(
            rules.allows_whole_tool("files.delete"),
            allows,
            "{effect:?}"
        );
        assert!(!rules.refuses_tool("files.read"), "{effect:?}");
        assert!(!rules.allows_whole_tool("files.read"), "{effect:?}");
    }
}

#[test]
fn forgetting_tools_keeps_the_other_rules() {
    let delete = call("files.delete", json!({}));
    let agenda = call("agenda.today", json!({}));
    let mut rules = Rules::new(&[
        rule("agenda.today", Decision::Allow),
        rule("files.delete", Decision::Deny),
    ])
    .unwrap();
    assert!(rules.forget(&["agenda.today".to_owned()]));
    assert_eq!(rules.effect(&agenda), None);
    assert_eq!(rules.effect(&delete), Some(Decision::Deny));
    assert!(!rules.forget(&["agenda.today".to_owned()]));
}

#[test]
fn a_rule_naming_no_tool_is_never_added() {
    let padded = rule(" files.delete", Decision::Deny);
    let said = RuleError::NoTool(" files.delete".to_owned());
    assert_eq!(Rules::new(std::slice::from_ref(&padded)).unwrap_err(), said);
    assert_eq!(Rules::default().push(padded).unwrap_err(), said);
}
