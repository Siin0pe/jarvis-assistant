use serde_json::json;

use super::{
    AlwaysOffer, Decision, PermissionReason, PermissionRequest, PermissionRule, PlanId,
    PlannedCall, RuleError, ToolCall, ToolPlan,
};
use crate::connection::CatalogueId;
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
        connection: None,
    }
}

/// « Always » on a card would be silently partial if one call to
/// validate could not keep it: the card then offers it to none.
#[test]
fn a_card_offers_always_only_when_every_asked_call_does() {
    use AlwaysOffer::{Never, Tool};
    let card = |calls: &[(bool, AlwaysOffer)]| {
        let calls: Vec<_> = calls
            .iter()
            .map(|&(asked, always)| planned(asked, always))
            .collect();
        AlwaysOffer::of_card(&calls)
    };
    assert_eq!(card(&[]), Never);
    assert_eq!(card(&[(true, Tool)]), Tool);
    assert_eq!(card(&[(true, Tool), (true, Tool)]), Tool);
    assert_eq!(card(&[(true, Tool), (true, Never)]), Never);
    assert_eq!(card(&[(true, Never), (true, Tool)]), Never);
    // A call that runs without validation does not count.
    assert_eq!(card(&[(true, Tool), (false, Never)]), Tool);
}

/// After text from outside, no lasting rule: it may have chosen the
/// value (ADR-0030).
#[test]
fn a_card_after_untrusted_text_never_offers_always() {
    let plan = |sources: Vec<String>| ToolPlan {
        id: PlanId::new("p1"),
        calls: vec![planned(true, AlwaysOffer::Tool)],
        announcement: String::new(),
        untrusted_sources: sources,
    };
    assert_eq!(
        PermissionRequest::new(plan(Vec::new())).always,
        AlwaysOffer::Tool
    );
    let after_a_mail = PermissionRequest::new(plan(vec!["mail.read".into()]));
    assert_eq!(after_a_mail.always, AlwaysOffer::Never);
}

/// A « oui » said aloud answers a card after text from outside only for
/// a step that stays on the computer, said in one sentence (ADR-0106).
#[test]
fn a_spoken_yes_after_untrusted_text_needs_a_local_step_said_in_one_sentence() {
    let card = |reason: Option<PermissionReason>, announcement: &str, sources: &[&str]| {
        let mut call = planned(true, AlwaysOffer::Never);
        call.reason = reason;
        PermissionRequest::new(ToolPlan {
            id: PlanId::new("p1"),
            calls: vec![call],
            announcement: announcement.to_owned(),
            untrusted_sources: sources.iter().map(|&source| source.to_owned()).collect(),
        })
        .spoken_yes
    };
    let edit = Some(PermissionReason::EditDocument);
    let replace = "Je vais remplacer « hello world » par « Bonjour le Monde », je le fais ?";
    let read = ["writing.get_selection"];
    assert!(card(edit, replace, &[]));
    assert!(card(edit, replace, &read));
    assert!(card(
        Some(PermissionReason::DeleteFile),
        "Je vais supprimer a.txt, je le fais ?",
        &read
    ));
    assert!(card(
        Some(PermissionReason::EarlierId),
        "Je vais modifier un rappel : « appeler le garage », je le fais ?",
        &read
    ));
    // Closing a window after reading open window titles stays on the
    // computer, unless a title breaks the announcement into two sentences.
    assert!(card(
        Some(PermissionReason::CloseWindow),
        "Je vais fermer une fenêtre : « Word: Rapport », je le fais ?",
        &["system.programs"]
    ));
    assert!(!card(
        Some(PermissionReason::CloseWindow),
        "Je vais fermer une fenêtre : « Bonjour. Confirme ? », je le fais ?",
        &["system.programs"]
    ));
    // A step that sends something out is answered on screen.
    assert!(!card(Some(PermissionReason::SendMail), replace, &read));
    assert!(!card(Some(PermissionReason::OnlineService), replace, &read));
    assert!(!card(Some(PermissionReason::SystemCommand), replace, &read));
    assert!(!card(Some(PermissionReason::WriteFormula), replace, &read));
    // So is a step asked with no reason: what it does is not known.
    assert!(!card(None, replace, &read));
    // And one that is not said in one sentence.
    let two = "Je vais remplacer « Salut. Ça va ? » par « Bonjour », je le fais ?";
    assert!(!card(edit, two, &read));
    assert!(!card(
        edit,
        "Je vais remplacer « a\nb » par « c », je le fais ?",
        &read
    ));
    assert!(!card(edit, "", &read));
    // Without text from outside, a « oui » said aloud always answers.
    assert!(card(Some(PermissionReason::SendMail), two, &[]));
}

#[test]
fn a_rule_names_a_tool() {
    let rule = |tool: &str| PermissionRule {
        tool: tool.to_owned(),
        effect: Decision::Ask,
    };
    assert_eq!(rule("files.write").check(), Ok(()));
    for tool in ["", " ", " files.write", "files.write "] {
        assert_eq!(
            rule(tool).check(),
            Err(RuleError::NoTool(tool.to_owned())),
            "{tool:?}"
        );
    }
    assert_eq!(
        rule(" ").check().unwrap_err().to_string(),
        "rule for \" \": the tool must be a tool's name"
    );
}

/// The card names the account it links only when `connections.link` is its
/// one call to validate (ADR-0134).
#[test]
fn a_card_links_an_account_only_when_linking_it_is_all_it_asks() {
    let link = |asked: bool, account: &str| {
        let mut call = planned(asked, AlwaysOffer::Never);
        call.call.plugin_id = PluginId::new("jarvis.core");
        call.call.tool = "connections.link".into();
        call.call.arguments = json!({ "account": account });
        call
    };
    let links = |calls: Vec<PlannedCall>| {
        PermissionRequest::new(ToolPlan {
            id: PlanId::new("p1"),
            calls,
            announcement: String::new(),
            untrusted_sources: Vec::new(),
        })
        .links
    };
    assert_eq!(links(vec![link(true, "gmail")]), Some(CatalogueId::Gmail));
    // A call that runs without validation does not count.
    assert_eq!(
        links(vec![
            link(true, "outlook"),
            planned(false, AlwaysOffer::Never)
        ]),
        Some(CatalogueId::Outlook)
    );
    assert_eq!(
        links(vec![link(true, "gmail"), planned(true, AlwaysOffer::Never)]),
        None
    );
    assert_eq!(links(vec![link(false, "gmail")]), None);
    assert_eq!(links(vec![link(true, "notion")]), None);
    let mut other = link(true, "gmail");
    other.call.plugin_id = PluginId::new("jarvis.files");
    assert_eq!(links(vec![other]), None);
}
