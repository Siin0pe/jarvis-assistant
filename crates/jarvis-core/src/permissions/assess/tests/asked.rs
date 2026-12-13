//! Asked in every mode: a tool the user set to « Demander » (ADR-0084),
//! and a mail sent, whatever a rule allows (EF-20).

use super::*;

fn read_policy() -> ToolPolicy {
    ToolPolicy {
        name: "files.read".to_owned(),
        confirm: None,
        read_only: true,
        summary: None,
        paths: Vec::new(),
        ..delete_policy()
    }
}

fn read() -> ToolCall {
    ToolCall {
        tool: "files.read".to_owned(),
        arguments: json!({}),
        ..delete("/home/me/a.txt")
    }
}

fn whole(tool: &str, effect: Decision) -> PermissionRule {
    PermissionRule {
        tool: tool.to_owned(),
        argument: None,
        pattern: None,
        effect,
    }
}

#[test]
fn a_tool_set_to_ask_is_asked_in_every_mode_with_no_always() {
    for mode in [
        ValidationMode::Off,
        ValidationMode::Sensitive,
        ValidationMode::Actions,
        ValidationMode::All,
    ] {
        let rules = settings(mode, &[whole("files.read", Decision::Ask)]);
        let planned = planned(assess_in(read(), &read_policy(), &rules, &[], &Paths));
        assert!(planned.needs_validation, "{mode:?}");
        assert_eq!(planned.call.decision, Some(Decision::Ask), "{mode:?}");
        assert_eq!(planned.always, AlwaysOffer::Never, "{mode:?}");
    }
}

#[test]
fn without_the_rule_the_mode_decides() {
    let off = settings(ValidationMode::Off, &[]);
    let planned = planned(assess_in(read(), &read_policy(), &off, &[], &Paths));
    assert!(!planned.needs_validation);
}

#[test]
fn ask_wins_over_a_narrower_allow_and_deny_over_ask() {
    let allowed = PermissionRule {
        tool: "files.delete".to_owned(),
        argument: Some("/path".to_owned()),
        pattern: Some("/home/me/*".to_owned()),
        effect: Decision::Allow,
    };
    let asked = settings(
        ValidationMode::Off,
        &[allowed, whole("files.delete", Decision::Ask)],
    );
    let planned = planned(assess_in(
        delete("/home/me/a.txt"),
        &delete_policy(),
        &asked,
        &[],
        &Paths,
    ));
    assert!(planned.needs_validation);
    let denied = settings(
        ValidationMode::Off,
        &[
            whole("files.delete", Decision::Ask),
            whole("files.delete", Decision::Deny),
        ],
    );
    let refused = assess_in(
        delete("/home/me/a.txt"),
        &delete_policy(),
        &denied,
        &[],
        &Paths,
    );
    assert!(matches!(refused, Assessed::Refused { .. }), "{refused:?}");
}

#[test]
fn an_ask_rule_on_a_value_is_refused() {
    let rule = PermissionRule {
        tool: "files.delete".to_owned(),
        argument: Some("/path".to_owned()),
        pattern: Some("/home/me/*".to_owned()),
        effect: Decision::Ask,
    };
    let err = Rules::compile(&[rule]).expect_err("an ask rule on a value was taken");
    assert!(err.contains("covers a whole tool"), "{err}");
}

fn send(to: &str) -> ToolCall {
    ToolCall {
        tool: "mail.send".to_owned(),
        arguments: json!({ "to": to, "subject": "Devis", "body": "Bonjour" }),
        ..delete("/real/a.txt")
    }
}

fn send_policy() -> ToolPolicy {
    ToolPolicy {
        name: "mail.send".to_owned(),
        confirm: Some(PermissionReason::SendMail),
        summary: Some(summary(
            "Send {/subject} to {/to}",
            "Envoyer {/subject} à {/to}",
        )),
        paths: Vec::new(),
        always_allow_by: Some("/to".to_owned()),
        ..delete_policy()
    }
}

#[test]
fn a_mail_sent_is_asked_in_every_mode_whatever_a_rule_allows_and_never_always() {
    let allow = PermissionRule {
        tool: "mail.send".to_owned(),
        argument: Some("/to".to_owned()),
        pattern: Some("paul@example.org".to_owned()),
        effect: Decision::Allow,
    };
    let whole = PermissionRule {
        argument: None,
        pattern: None,
        ..allow.clone()
    };
    for mode in [
        ValidationMode::Off,
        ValidationMode::Sensitive,
        ValidationMode::Actions,
        ValidationMode::All,
    ] {
        for rules in [Vec::new(), vec![allow.clone()], vec![whole.clone()]] {
            let planned = planned(assess_in(
                send("paul@example.org"),
                &send_policy(),
                &settings(mode, &rules),
                &[],
                &Paths,
            ));
            assert!(planned.needs_validation, "{mode:?} {rules:?}");
            assert_eq!(planned.reason, Some(PermissionReason::SendMail));
            assert_eq!(planned.call.decision, Some(Decision::Ask));
            assert_eq!(planned.always, AlwaysOffer::Never, "{mode:?} {rules:?}");
        }
    }
}
