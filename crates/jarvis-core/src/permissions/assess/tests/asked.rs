//! Each tool's permission (ADR-0084): « Demander » asks, « Toujours » runs,
//! a mail sent and an invitation included (EF-20).

use super::*;

fn read_policy() -> ToolPolicy {
    ToolPolicy {
        name: "files.read".to_owned(),
        confirm: None,
        access: ToolAccess::Reads,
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

#[test]
fn a_tool_set_to_ask_is_asked_with_no_always() {
    let rules = settings(&[whole("files.read", Decision::Ask)]);
    let planned = planned(assess_in(read(), &read_policy(), &rules, &[], &Paths));
    assert!(planned.needs_validation);
    assert_eq!(planned.call.decision, Some(Decision::Ask));
    assert_eq!(planned.always, AlwaysOffer::Never);
}

#[test]
fn a_read_runs_by_default() {
    let planned = planned(assess_in(
        read(),
        &read_policy(),
        &settings(&[]),
        &[],
        &Paths,
    ));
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
    let asked = settings(&[allowed, whole("files.delete", Decision::Ask)]);
    let planned = planned(assess_in(
        delete("/home/me/a.txt"),
        &delete_policy(),
        &asked,
        &[],
        &Paths,
    ));
    assert!(planned.needs_validation);
    let denied = settings(&[
        whole("files.delete", Decision::Ask),
        whole("files.delete", Decision::Deny),
    ]);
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

fn invite_policy() -> ToolPolicy {
    ToolPolicy {
        name: "agenda.create".to_owned(),
        confirm: Some(PermissionReason::Invite),
        confirm_when: Some("/with".to_owned()),
        summary: Some(summary("Invite {/with}", "Inviter {/with}")),
        paths: Vec::new(),
        ..delete_policy()
    }
}

fn invite(with: &str) -> ToolCall {
    ToolCall {
        tool: "agenda.create".to_owned(),
        arguments: json!({ "title": "Point", "with": with }),
        ..delete("/real/a.txt")
    }
}

/// A mail sent and an invitation ask by default, offering « always » for
/// the whole tool, and take each of the three permissions.
#[test]
fn a_mail_sent_or_an_invitation_takes_each_of_the_three_permissions() {
    for (tool, call, policy) in [
        ("mail.send", send("paul@example.org"), send_policy()),
        ("agenda.create", invite("paul@example.org"), invite_policy()),
    ] {
        let [default, always, ask] = every_permission(tool);
        let asked = planned(assess_in(call.clone(), &policy, &default, &[], &Paths));
        assert!(asked.needs_validation, "{tool}");
        assert_eq!(asked.call.decision, Some(Decision::Ask), "{tool}");
        assert_eq!(asked.always, AlwaysOffer::Tool, "{tool}");

        let ran = planned(assess_in(call.clone(), &policy, &always, &[], &Paths));
        assert!(!ran.needs_validation, "{tool}");
        assert_eq!(ran.call.decision, Some(Decision::Allow), "{tool}");

        let set_to_ask = planned(assess_in(call.clone(), &policy, &ask, &[], &Paths));
        assert!(set_to_ask.needs_validation, "{tool}");
        assert_eq!(set_to_ask.always, AlwaysOffer::Never, "{tool}");

        let never = settings(&[whole(tool, Decision::Deny)]);
        let refused = assess_in(call, &policy, &never, &[], &Paths);
        assert!(matches!(refused, Assessed::Refused { .. }), "{tool}");
    }
}

#[test]
fn confirm_when_asks_only_when_its_argument_is_given() {
    let invite = ToolPolicy {
        name: "agenda.create".to_owned(),
        confirm: Some(PermissionReason::Invite),
        confirm_when: Some("/attendees".to_owned()),
        access: ToolAccess::Changes,
        summary: Some(summary("Create {/title}", "Créer {/title}")),
        paths: Vec::new(),
        ids: Vec::new(),
        always_allow_by: None,
        untrusted_output: false,
        live_data: false,
        opens: Vec::new(),
        shows_screen: false,
        slow: None,
        label: None,
    };
    let event = |attendees: Value| ToolCall {
        tool: "agenda.create".to_owned(),
        arguments: json!({ "title": "Point", "attendees": attendees }),
        ..delete("/x")
    };
    let rules = settings(&[]);
    let alone = planned(assess_in(event(json!([])), &invite, &rules, &[], &Paths));
    let with_paul = planned(assess_in(
        event(json!(["paul@x.fr"])),
        &invite,
        &rules,
        &[],
        &Paths,
    ));
    assert!(!alone.needs_validation);
    assert!(with_paul.needs_validation);
    assert_eq!(with_paul.summary, "Créer Point");
}
