//! A `deny` rule on an argument that is not a string (ADR-0058), in
//! the real agent loop: a list holding a denied value, or a value the rule
//! cannot read, runs nothing; a list it does not name follows the tool's
//! permission.

#![expect(
    clippy::expect_used,
    reason = "the shared fakes expect outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod support;

use std::sync::Arc;

use fakes::{calls, context, run, says, text_of};
use jarvis_protocol::{Decision, PermissionRule, PermissionSettings, UserDecision};
use support::{Setup, decide, next_card, ran, settings, setup_with, whole};

/// `files.delete` with the argument `to`, under a rule that denies the
/// addresses of one domain in it, the tool set to « Toujours » when
/// `always`.
async fn deleting(to: &str, always: bool) -> Setup {
    let arguments = format!(r#"{{"path":"/real/a.txt","to":{to}}}"#);
    setup_with(
        vec![calls(&[("files.delete", &arguments)]), says(&["ok"])],
        PermissionSettings {
            rules: [PermissionRule {
                tool: "files.delete".to_owned(),
                argument: Some("/to".to_owned()),
                pattern: Some("*@x.fr".to_owned()),
                effect: Decision::Deny,
            }]
            .into_iter()
            .chain(always.then(|| whole("files.delete", Decision::Allow)))
            .collect(),
            ..settings()
        },
    )
    .await
}

#[tokio::test]
async fn a_denied_element_or_an_unreadable_value_runs_nothing() {
    // One denied list and one unreadable value show the wiring: the values
    // themselves are the unit tests of `permissions/rules.rs`.
    for to in [r#"["b@y.fr","a@x.fr"]"#, "3"] {
        // « Toujours »: only the rule stands in the way.
        let s = deleting(to, true).await;
        run(&s.engine, context("supprime a.txt", vec![])).await;
        assert_eq!(ran(&s.tools), Vec::<String>::new(), "{to}");
        let result = text_of(s.model.requests()[1].messages.last().unwrap());
        assert!(result.contains("a permission rule refuses it"), "{result}");
    }
}

#[tokio::test]
async fn a_list_without_a_denied_element_follows_the_tool_s_permission() {
    let to = r#"["b@y.fr","c@z.fr"]"#;
    let s = deleting(to, true).await;
    run(&s.engine, context("supprime a.txt", vec![])).await;
    assert_eq!(ran(&s.tools), ["/real/a.txt"]);

    // Its default: the deletion is asked, as without the rule.
    let mut s = deleting(to, false).await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("supprime a.txt", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    assert_eq!(ran(&s.tools), Vec::<String>::new());
    decide(&s.gate, &plan, UserDecision::AllowOnce, Vec::new()).await;
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), ["/real/a.txt"]);
}
