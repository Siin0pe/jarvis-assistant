//! Each tool's permission (ADR-0084): « Demander » asks, « Toujours » runs,
//! a mail sent and an invitation included (EF-20).

use jarvis_protocol::{PermissionRequest, PlanId, ToolPlan};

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
fn ask_wins_over_allow_and_deny_over_ask() {
    let asked = settings(&[
        whole("files.delete", Decision::Allow),
        whole("files.delete", Decision::Ask),
    ]);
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
        content_by: None,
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

/// An invitation asks by default, offering « always » for the whole tool,
/// and takes each of the three permissions.
#[test]
fn an_invitation_takes_each_of_the_three_permissions() {
    let (tool, policy) = ("agenda.create", invite_policy());
    let call = invite("paul@example.org");
    let [default, always, ask] = every_permission(tool);
    let asked = planned(assess_in(call.clone(), &policy, &default, &[], &Paths));
    assert!(asked.needs_validation);
    assert_eq!(asked.call.decision, Some(Decision::Ask));
    assert_eq!(asked.always, AlwaysOffer::Tool);

    let ran = planned(assess_in(call.clone(), &policy, &always, &[], &Paths));
    assert!(!ran.needs_validation);
    assert_eq!(ran.call.decision, Some(Decision::Allow));

    let set_to_ask = planned(assess_in(call.clone(), &policy, &ask, &[], &Paths));
    assert!(set_to_ask.needs_validation);
    assert_eq!(set_to_ask.always, AlwaysOffer::Never);

    let never = settings(&[whole(tool, Decision::Deny)]);
    let refused = assess_in(call, &policy, &never, &[], &Paths);
    assert!(matches!(refused, Assessed::Refused { .. }));
}

/// A mail sent is asked each time: « Toujours » does not run it, and the
/// card offers no « always ».
#[test]
fn a_mail_sent_is_asked_whatever_its_permission() {
    let call = send("paul@example.org");
    let [default, always, ask] = every_permission("mail.send");
    for set in [default, always, ask] {
        let asked = planned(assess_in(call.clone(), &send_policy(), &set, &[], &Paths));
        assert!(asked.needs_validation);
        assert_eq!(asked.call.decision, Some(Decision::Ask));
        assert_eq!(asked.always, AlwaysOffer::Never);
    }
    let never = settings(&[whole("mail.send", Decision::Deny)]);
    let refused = assess_in(call, &send_policy(), &never, &[], &Paths);
    assert!(matches!(refused, Assessed::Refused { .. }));
}

/// An Excel formula is asked each time: « Toujours » does not run it, the
/// card offers no « always », and shows sheet, cell, workbook then formula.
#[test]
fn a_formula_is_asked_whatever_its_permission() {
    let policy = ToolPolicy {
        name: "xlsx.write_formula".to_owned(),
        confirm: Some(PermissionReason::WriteFormula),
        summary: Some(summary(
            "Write a formula in {/sheet}!{/cell} of {/document}: \"{/formula}\"",
            "Écrire une formule dans {/sheet}!{/cell} de {/document} : « {/formula} »",
        )),
        paths: Vec::new(),
        ..delete_policy()
    };
    let call = ToolCall {
        plugin_id: PluginId::new("jarvis.office"),
        tool: "xlsx.write_formula".to_owned(),
        arguments: json!({
            "document": "Budget.xlsx",
            "sheet": "Janvier",
            "cell": "B13",
            "formula": "=SUM(B2:B12)"
        }),
        ..delete("/real/a.txt")
    };
    let [default, always, ask] = every_permission("xlsx.write_formula");
    for set in [default, always, ask] {
        let asked = planned(assess_in(call.clone(), &policy, &set, &[], &Paths));
        assert!(asked.needs_validation);
        assert_eq!(asked.reason, Some(PermissionReason::WriteFormula));
        assert_eq!(asked.call.decision, Some(Decision::Ask));
        assert_eq!(asked.always, AlwaysOffer::Never);
        assert_eq!(
            asked.summary,
            "Écrire une formule dans Janvier!B13 de Budget.xlsx : « =SUM(B2:B12) »"
        );
    }
    let never = settings(&[whole("xlsx.write_formula", Decision::Deny)]);
    let refused = assess_in(call, &policy, &never, &[], &Paths);
    assert!(matches!(refused, Assessed::Refused { .. }));
}

/// A formula written to a file inside a protected folder keeps `WriteFormula`:
/// it stays asked each time and still refuses a spoken « oui » after untrusted
/// text (ADR-0106).
#[test]
fn a_formula_in_a_protected_folder_keeps_its_reason_and_refuses_spoken_yes() {
    let policy = ToolPolicy {
        name: "xlsx.write_formula_file".to_owned(),
        confirm: Some(PermissionReason::WriteFormula),
        summary: Some(summary(
            "Write a formula in {/sheet}!{/cell} of {/path}: \"{/formula}\"",
            "Écrire une formule dans {/sheet}!{/cell} de {/path} : « {/formula} »",
        )),
        paths: vec!["/path".to_owned()],
        ..delete_policy()
    };
    let call = ToolCall {
        plugin_id: PluginId::new("jarvis.office"),
        tool: "xlsx.write_formula_file".to_owned(),
        arguments: json!({
            "path": "/real/secret/budget.xlsx",
            "sheet": "Janvier",
            "cell": "B13",
            "formula": "=SUM(B2:B12)"
        }),
        ..delete("/real/a.txt")
    };
    let protected = [PathBuf::from("/real/secret")];
    for set in every_permission("xlsx.write_formula_file") {
        let asked = planned(assess_in(call.clone(), &policy, &set, &protected, &Paths));
        assert!(asked.needs_validation);
        assert_eq!(asked.reason, Some(PermissionReason::WriteFormula));
        assert_eq!(asked.always, AlwaysOffer::Never);
        let plan = ToolPlan {
            id: PlanId::new("p1"),
            announcement: "Je vais écrire une formule, je le fais ?".to_owned(),
            calls: vec![asked],
            untrusted_sources: vec!["Lire un mail".to_owned()],
        };
        assert!(!PermissionRequest::new(plan).spoken_yes);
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
        path_lookup: None,
        ids: Vec::new(),
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        live_data: false,
        hears_request: false,
        mail: None,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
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
