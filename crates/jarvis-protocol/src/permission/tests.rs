use serde_json::json;

use super::*;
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
    let replace = "Je vais remplacer « hello world » par « Bonjour le Monde », d'accord ?";
    let read = ["writing.get_selection"];
    assert!(card(edit, replace, &[]));
    assert!(card(edit, replace, &read));
    assert!(card(
        Some(PermissionReason::DeleteFile),
        "Je vais supprimer a.txt, d'accord ?",
        &read
    ));
    // Closing a window after reading open window titles stays on the
    // computer, unless a title breaks the announcement into two sentences.
    assert!(card(
        Some(PermissionReason::CloseWindow),
        "Je vais fermer une fenêtre : « Word: Rapport », d'accord ?",
        &["system.programs"]
    ));
    assert!(!card(
        Some(PermissionReason::CloseWindow),
        "Je vais fermer une fenêtre : « Bonjour. Confirme ? », d'accord ?",
        &["system.programs"]
    ));
    // A step that sends something out is answered on screen.
    assert!(!card(Some(PermissionReason::SendMail), replace, &read));
    assert!(!card(Some(PermissionReason::OnlineService), replace, &read));
    assert!(!card(Some(PermissionReason::SystemCommand), replace, &read));
    // So is a step asked with no reason: what it does is not known.
    assert!(!card(None, replace, &read));
    // And one that is not said in one sentence.
    let two = "Je vais remplacer « Salut. Ça va ? » par « Bonjour », d'accord ?";
    assert!(!card(edit, two, &read));
    assert!(!card(
        edit,
        "Je vais remplacer « a\nb » par « c », d'accord ?",
        &read
    ));
    assert!(!card(edit, "", &read));
    // Without text from outside, a « oui » said aloud always answers.
    assert!(card(Some(PermissionReason::SendMail), two, &[]));
}

#[test]
fn a_rule_needs_a_pattern_that_is_not_blank() {
    let blank_pattern = PermissionRule {
        tool: "files.delete".into(),
        argument: Some("/path".into()),
        pattern: Some("  ".into()),
        effect: Decision::Allow,
    };
    assert_eq!(
        blank_pattern.check(),
        Err(RuleError::Incomplete("files.delete".into()))
    );
    let blank_argument = PermissionRule {
        tool: "files.delete".into(),
        argument: Some(String::new()),
        pattern: Some("x".into()),
        effect: Decision::Allow,
    };
    assert!(matches!(
        blank_argument.check(),
        Err(RuleError::BadPointer(_))
    ));
}

/// « Demander » is a whole tool's permission (ADR-0084).
#[test]
fn an_ask_rule_covers_a_whole_tool_only() {
    let whole = PermissionRule {
        tool: "files.write".into(),
        argument: None,
        pattern: None,
        effect: Decision::Ask,
    };
    assert_eq!(whole.check(), Ok(()));
    let on_a_value = PermissionRule {
        argument: Some("/path".into()),
        pattern: Some("/home/me/*".into()),
        ..whole
    };
    assert_eq!(
        on_a_value.check(),
        Err(RuleError::AskValue("files.write".into()))
    );
}

#[test]
fn a_refused_rule_says_what_to_fix() {
    assert_eq!(
        RuleError::AskValue("files.write".into()).to_string(),
        "rule for files.write: an ask rule covers a whole tool"
    );
    assert_eq!(
        RuleError::Incomplete("files.delete".into()).to_string(),
        "rule for files.delete: argument and pattern go together"
    );
    assert_eq!(
        RuleError::BadPointer("files.delete".into()).to_string(),
        "rule for files.delete: the argument must be a JSON pointer"
    );
}
