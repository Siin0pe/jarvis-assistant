//! The gate with the real resolver, on a move that only changes a name's case
//! (ADR-0092): the tool gets the name as the call wrote it.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use jarvis_core::{EventBus, OwnFolders, PermissionGate, PlanFacts, PlanGate, Verdict};
use jarvis_protocol::{
    Lang, PermissionSettings, PluginId, ToolAccess, ToolCall, ToolCallId, ToolPolicy, TurnId,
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
        summary: None,
        paths: vec!["/from".to_owned(), "/to".to_owned()],
        always_allow_by: None,
        content_by: None,
        untrusted_output: false,
        live_data: false,
        opens: Vec::new(),
        slow: None,
        receipt: None,
        suggestion: None,
        label: None,
    }
}

/// The source and the target the tool gets for a move from `from` to `to`.
async fn moved(root: &Path, from: &Path, to: &Path) -> (String, String) {
    let gate = PermissionGate::new(
        EventBus::new(),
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
            protected_folders: Vec::new(),
            forbidden_folders: Vec::new(),
            folder_deletion: false,
        },
    )
    .unwrap();
    gate.register(&PluginId::new("jarvis.files"), vec![files_move()]);
    let call = ToolCall {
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
    };
    let mut reviewed = gate
        .review(
            &TurnId::new("turn"),
            vec![call],
            &PlanFacts {
                lang: Lang::Fr,
                untrusted_sources: &[],
                settings_now: &HashMap::new(),
                plugins_off: &HashMap::new(),
                named: &HashMap::new(),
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
    // Onto another file, which keeps its own spelling.
    assert_eq!(
        moved(&dir, &dir.join("other.txt"), &dir.join("report.txt")).await,
        (text(&dir.join("other.txt")), disk)
    );
}
