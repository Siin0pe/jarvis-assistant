//! Jarvis's installation folder (JAR-296, ADR-0077): its programs and the
//! plugins' manifests read at the next start are refused like the data
//! folder, with no question, whatever the mode and the rules say, and so is
//! a change to a folder that holds it. The unit tests of `Folders::place`
//! judge the paths alone; these go through the gate and the agent loop.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod support;

use std::time::Duration;

use fakes::{calls, context, run, says, text_of};
use jarvis_protocol::{Decision, PermissionRule, PermissionSettings, ValidationMode};
use support::{ran, settings, setup_with};

/// The model's turn on `call`, under a rule that allows every call of its
/// tool, in `off` mode: nothing the user set asks a card. Returns what ran
/// and the result the model read.
async fn refused_at_once(tool: &str, arguments: &str) -> (Vec<String>, String) {
    let allow = PermissionRule {
        tool: tool.to_owned(),
        argument: None,
        pattern: None,
        effect: Decision::Allow,
    };
    let s = setup_with(
        vec![calls(&[(tool, arguments)]), says(&["ok"])],
        PermissionSettings {
            rules: vec![allow],
            protected_folders: Vec::new(),
            forbidden_folders: Vec::new(),
            ..settings(ValidationMode::Off)
        },
    )
    .await;
    tokio::time::timeout(
        Duration::from_secs(5),
        run(&s.engine, context("change le plugin", vec![])),
    )
    .await
    .expect("refused at once, no card waits");
    let result = text_of(s.model.requests()[1].messages.last().expect("a result"));
    (ran(&s.tools), result)
}

#[tokio::test]
async fn a_plugin_manifest_of_the_installation_is_refused_without_a_question() {
    // A manifest says which calls run without a card: writing it would
    // choose what runs at the next start (ADR-0060).
    let (ran, result) = refused_at_once(
        "files.read",
        r#"{"path":"/APPS/Jarvis/plugins/files/jarvis-plugin.toml"}"#,
    )
    .await;
    assert_eq!(ran, Vec::<String>::new());
    assert!(result.contains("installation folder"), "{result}");
}

#[tokio::test]
async fn deleting_the_folder_that_holds_the_installation_is_refused() {
    let (ran, result) = refused_at_once("files.delete", r#"{"path":"/apps"}"#).await;
    assert_eq!(ran, Vec::<String>::new());
    assert!(
        result.contains("holds Jarvis's installation folder"),
        "{result}"
    );
}

#[tokio::test]
async fn a_folder_beside_the_installation_is_not_refused() {
    // Only the installation itself: a sibling whose name starts the same
    // runs under the rule that allows it.
    let (ran, _) = refused_at_once("files.read", r#"{"path":"/apps/jarvis-notes/todo.txt"}"#).await;
    assert_eq!(ran, ["/apps/jarvis-notes/todo.txt"]);
}
