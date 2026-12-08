//! A `deny` rule on an argument that is not a string (JAR-215, ADR-0058), in
//! the real agent loop: a list holding a denied value, or a value the rule
//! cannot read, runs nothing in any mode; a list it does not name follows
//! the validation mode.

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
use jarvis_protocol::{Decision, PermissionRule, PermissionSettings, UserDecision, ValidationMode};
use support::{Setup, decide, next_card, ran, settings, setup_with};

/// `files.delete` with the argument `to`, under a rule that denies the
/// addresses of one domain in it.
async fn deleting(to: &str, validation: ValidationMode) -> Setup {
    let arguments = format!(r#"{{"path":"/real/a.txt","to":{to}}}"#);
    setup_with(
        vec![calls(&[("files.delete", &arguments)]), says(&["ok"])],
        PermissionSettings {
            rules: vec![PermissionRule {
                tool: "files.delete".to_owned(),
                argument: Some("/to".to_owned()),
                pattern: Some("*@x.fr".to_owned()),
                effect: Decision::Deny,
            }],
            ..settings(validation)
        },
    )
    .await
}

#[tokio::test]
async fn a_denied_element_or_an_unreadable_value_runs_nothing() {
    // One denied list and one unreadable value show the wiring: the values
    // themselves are the unit tests of `permissions/rules.rs`.
    for to in [r#"["b@y.fr","a@x.fr"]"#, "3"] {
        // `off`: only the rule stands in the way.
        let s = deleting(to, ValidationMode::Off).await;
        run(&s.engine, context("supprime a.txt", vec![])).await;
        assert_eq!(ran(&s.tools), Vec::<String>::new(), "{to}");
        let result = text_of(s.model.requests()[1].messages.last().unwrap());
        assert!(result.contains("a permission rule refuses it"), "{result}");
    }
}

#[tokio::test]
async fn a_list_without_a_denied_element_follows_the_validation_mode() {
    let to = r#"["b@y.fr","c@z.fr"]"#;
    let s = deleting(to, ValidationMode::Off).await;
    run(&s.engine, context("supprime a.txt", vec![])).await;
    assert_eq!(ran(&s.tools), ["/real/a.txt"]);

    // `sensitive`: the deletion is asked, as without the rule.
    let mut s = deleting(to, ValidationMode::Sensitive).await;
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
