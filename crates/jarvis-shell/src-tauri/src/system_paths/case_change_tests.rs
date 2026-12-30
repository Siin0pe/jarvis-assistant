//! The gate with the real resolver, on a move that only changes a name's case
//! (ADR-0092): the tool gets the name as the call wrote it.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use jarvis_core::{EventBus, OwnFolders, PermissionGate, PlanFacts, PlanGate, Verdict};
use jarvis_protocol::{
    AlwaysOffer, Command, Event, Lang, Localized, PermissionReason, PermissionSettings, PluginId,
    ToolAccess, ToolCall, ToolCallId, ToolPolicy, TurnId, UserDecision,
};
use tokio_util::sync::CancellationToken;

use super::SystemPaths;
use super::tests::NoStore;

/// `files.move`, which runs with no card.
fn files_move() -> ToolPolicy {
    ToolPolicy {
        ids: Vec::new(),
        name: "files.move".to_owned(),
        confirm: None,
        confirm_when: None,
        access: ToolAccess::Changes,
        summary: Some(Localized::en_fr(
            "Move {/from} to {/to}",
            "Déplacer {/from} vers {/to}",
        )),
        paths: vec!["/from".to_owned(), "/to".to_owned()],
        path_lookup: None,
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        hears_request: false,
        mail: None,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        label: None,
        card: Vec::new(),
    }
}

/// A gate with `files.move` and `protected` folders.
fn gate_for(root: &Path, bus: EventBus, protected: Vec<String>) -> PermissionGate {
    let gate = PermissionGate::new(
        bus,
        Arc::new(SystemPaths),
        Arc::new(NoStore),
        OwnFolders {
            data: root.join("data").to_str().unwrap(),
            models: root.join("models").to_str().unwrap(),
            installation: &[],
        },
        PermissionSettings {
            revision: 0,
            rules: Vec::new(),
            protected_folders: protected,
            forbidden_folders: Vec::new(),
            folder_deletion: false,
        },
        Arc::new(jarvis_plugins::known_services()),
    )
    .unwrap();
    gate.register(&PluginId::new("jarvis.files"), vec![files_move()]);
    gate
}

/// A `files.move` call from `from` to `to`.
fn move_call(from: &Path, to: &Path) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("call"),
        plugin_id: PluginId::new("jarvis.files"),
        tool: "files.move".to_owned(),
        arguments: serde_json::json!({
            "from": from.to_str().unwrap(),
            "to": to.to_str().unwrap(),
        }),
        decision: None,
        summary: None,
        label: None,
    }
}

/// The source and the target the tool gets for a move from `from` to `to`.
async fn moved(root: &Path, from: &Path, to: &Path) -> (String, String) {
    let gate = gate_for(root, EventBus::new(), Vec::new());
    let mut reviewed = gate
        .review(
            &TurnId::new("turn"),
            vec![move_call(from, to)],
            &PlanFacts {
                lang: Lang::Fr,
                untrusted_sources: &[],
                settings_now: &HashMap::new(),
                plugins_off: &HashMap::new(),
                named: &HashMap::new(),
                earlier_ids: &[],
                found: &[],
            },
            &CancellationToken::new(),
        )
        .await;
    let reviewed = reviewed.remove(0);
    assert_eq!(reviewed.verdict, Verdict::Allow);
    let argument = |name: &str| reviewed.call.arguments[name].as_str().unwrap().to_owned();
    (argument("from"), argument("to"))
}

fn text(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}

#[tokio::test]
async fn a_move_that_changes_only_the_case_gives_the_tool_the_new_name() {
    let temp = tempfile::tempdir().unwrap();
    let dir = soft_canonicalize::soft_canonicalize(temp.path()).unwrap();
    std::fs::write(dir.join("report.txt"), "").unwrap();
    std::fs::create_dir(dir.join("photos")).unwrap();
    for (old, new) in [("report.txt", "Report.txt"), ("photos", "Photos")] {
        assert_eq!(
            moved(&dir, &dir.join(old), &dir.join(new)).await,
            (text(&dir.join(old)), text(&dir.join(new)))
        );
    }
}

#[tokio::test]
async fn any_other_move_gives_the_tool_the_disk_spelling() {
    let temp = tempfile::tempdir().unwrap();
    let dir = soft_canonicalize::soft_canonicalize(temp.path()).unwrap();
    std::fs::write(dir.join("Report.txt"), "").unwrap();
    std::fs::write(dir.join("other.txt"), "").unwrap();
    let disk = text(&dir.join("Report.txt"));
    // A source in the wrong case, its target written as the disk has it.
    assert_eq!(
        moved(&dir, &dir.join("report.txt"), &dir.join("Report.txt")).await,
        (disk.clone(), disk.clone())
    );
    // The same wrong-case name written twice keeps the disk spelling.
    assert_eq!(
        moved(&dir, &dir.join("report.txt"), &dir.join("report.txt")).await,
        (disk.clone(), disk.clone())
    );
    // Onto another file, which keeps its own spelling.
    assert_eq!(
        moved(&dir, &dir.join("other.txt"), &dir.join("report.txt")).await,
        (text(&dir.join("other.txt")), disk)
    );
}

#[tokio::test]
async fn a_case_only_move_in_a_protected_folder_is_asked_with_the_new_case() {
    let temp = tempfile::tempdir().unwrap();
    let dir = soft_canonicalize::soft_canonicalize(temp.path()).unwrap();
    let ssh = dir.join(".ssh");
    std::fs::create_dir(&ssh).unwrap();
    std::fs::write(ssh.join("config"), "").unwrap();
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let gate = gate_for(&dir, bus, vec![text(&ssh)]);
    let call = move_call(&ssh.join("config"), &ssh.join("Config"));
    let mut review = tokio::spawn({
        let gate = gate.clone();
        async move {
            gate.review(
                &TurnId::new("turn"),
                vec![call],
                &PlanFacts {
                    lang: Lang::Fr,
                    untrusted_sources: &[],
                    settings_now: &HashMap::new(),
                    plugins_off: &HashMap::new(),
                    named: &HashMap::new(),
                    earlier_ids: &[],
                    found: &[],
                },
                &CancellationToken::new(),
            )
            .await
        }
    });
    let mut card = None;
    let reviewed = loop {
        tokio::select! {
            reviewed = &mut review => break reviewed.unwrap(),
            event = events.recv() => {
                if let Event::PermissionRequest { request } = event.unwrap().event {
                    gate.try_handle(Command::PermissionDecide {
                        plan_id: request.plan.id.clone(),
                        decision: UserDecision::Deny,
                        rejected: Vec::new(),
                    })
                    .await
                    .unwrap();
                    card = Some(request.plan);
                }
            }
        }
    };
    let planned = &card.expect("a card").calls[0];
    let old = text(&ssh.join("config"));
    let new = text(&ssh.join("Config"));
    assert_eq!(planned.reason, Some(PermissionReason::ProtectedFolder));
    assert_eq!(planned.always, AlwaysOffer::Never);
    assert_eq!(planned.summary, format!("Déplacer {old} vers {new}"));
    assert_eq!(reviewed[0].verdict, Verdict::UserRefused);
}
