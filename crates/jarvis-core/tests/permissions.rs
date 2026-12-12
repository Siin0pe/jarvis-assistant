//! The permission gate (JAR-8, JAR-122, spec §6.6, ADR-0007, ADR-0010,
//! ADR-0028) in the real agent loop, with fake tools that record their
//! calls: a protected folder is asked in every mode and allowed this time
//! only; Jarvis's data folder, a refusal or no answer runs nothing; « oui »
//! runs the canonical arguments; « toujours » adds one precise rule.

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod support;

use std::sync::Arc;
use std::time::Duration;

use fakes::{calls, context, run, says, text_of};
use futures::StreamExt;
use jarvis_core::{EventBus, OwnFolders, PermissionGate};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Decision, Engine, Event, Lang, PermissionReason,
    PermissionRule, PermissionSettings, UserDecision, ValidationMode,
};
use support::{Paths, Saved, decide, next_card, ran, settings, setup, setup_with};
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn a_protected_folder_is_asked_even_in_off_mode_and_allowed_this_time_only() {
    // « Toujours » on the card: the read runs, and no rule is added, so the
    // same read is asked again (ADR-0028).
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/link/secret/key"}"#)]),
            says(&["ok"]),
            calls(&[("files.read", r#"{"path":"/link/secret/key"}"#)]),
            says(&["ok"]),
        ],
        ValidationMode::Off,
    )
    .await;
    for _ in 0..2 {
        let turn = tokio::spawn({
            let engine = Arc::clone(&s.engine);
            async move { run(&engine, context("lis ma clé", vec![])).await }
        });
        let plan = next_card(&mut s.events).await;
        assert_eq!(
            plan.calls[0].reason,
            Some(PermissionReason::ProtectedFolder),
            "{plan:?}"
        );
        assert!(plan.calls[0].needs_validation);
        assert_eq!(
            decide(&s.gate, &plan, UserDecision::AlwaysAllow, Vec::new()).await,
            CommandOutcome::Accepted
        );
        turn.await.unwrap();
    }
    assert_eq!(ran(&s.tools), ["/real/secret/key", "/real/secret/key"]);
    assert!(s.saved.0.lock().is_empty(), "no rule recorded");
}

#[tokio::test]
async fn a_protected_folder_refused_on_the_card_runs_nothing() {
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/real/secret/key"}"#)]),
            says(&["d'accord"]),
        ],
        ValidationMode::Off,
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("lis ma clé", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    decide(&s.gate, &plan, UserDecision::Deny, Vec::new()).await;
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), Vec::<String>::new());
}

#[tokio::test]
async fn non_runs_nothing() {
    let mut s = setup(
        vec![
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["d'accord"]),
        ],
        ValidationMode::Sensitive,
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("supprime a.txt", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    // Said by its name, and asked: a card waits for the answer.
    assert_eq!(plan.announcement, "Je vais supprimer a.txt, d'accord ?");
    assert_eq!(plan.calls[0].summary, "Supprimer /real/a.txt");
    // Nothing from outside was read before this step.
    assert_eq!(plan.untrusted_sources, Vec::<String>::new());
    assert_eq!(
        decide(&s.gate, &plan, UserDecision::Deny, Vec::new()).await,
        CommandOutcome::Accepted
    );
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), Vec::<String>::new());
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("the user refused"), "{result}");
}

#[tokio::test]
async fn no_answer_before_the_turn_ends_runs_nothing() {
    let mut s = setup(
        vec![calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)])],
        ValidationMode::Sensitive,
    )
    .await;
    let cancel = CancellationToken::new();
    let stream = s
        .engine
        .run_turn(context("supprime a.txt", vec![]), cancel.clone());
    let turn = tokio::spawn(stream.collect::<Vec<_>>());
    let plan = next_card(&mut s.events).await;
    cancel.cancel();
    tokio::time::timeout(Duration::from_secs(5), turn)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(ran(&s.tools), Vec::<String>::new());
    // The card is closed: a late « oui » runs nothing.
    assert!(matches!(
        decide(&s.gate, &plan, UserDecision::AllowOnce, Vec::new()).await,
        CommandOutcome::Rejected {
            error: CommandError::UnknownPlan { .. }
        }
    ));
}

#[tokio::test]
async fn oui_runs_the_canonical_paths_except_the_rejected_call() {
    let mut s = setup(
        vec![
            calls(&[
                ("files.delete", r#"{"path":"/link/a.txt"}"#),
                ("files.delete", r#"{"path":"/link/b.txt"}"#),
            ]),
            says(&["fait"]),
        ],
        ValidationMode::Sensitive,
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("supprime a et b", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    let b = plan.calls[1].call.id.clone();
    assert_eq!(
        decide(&s.gate, &plan, UserDecision::AllowOnce, vec![b]).await,
        CommandOutcome::Accepted
    );
    turn.await.unwrap();
    // What was validated is what ran: the canonical path.
    assert_eq!(ran(&s.tools), ["/real/a.txt"]);
}

#[tokio::test]
async fn toujours_adds_one_precise_rule() {
    let mut s = setup(
        vec![
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["fait"]),
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["fait"]),
        ],
        ValidationMode::Sensitive,
    )
    .await;
    let first = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("supprime a.txt", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    decide(&s.gate, &plan, UserDecision::AlwaysAllow, Vec::new()).await;
    first.await.unwrap();

    let saved = s.saved.0.lock().clone();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].revision, 1);
    assert_eq!(
        saved[0].rules,
        [PermissionRule {
            tool: "files.delete".to_owned(),
            argument: Some("/path".to_owned()),
            pattern: Some("/real/a.txt".to_owned()),
            effect: Decision::Allow,
        }]
    );
    // The same command again: no card, it runs.
    run(&s.engine, context("encore", vec![])).await;
    assert_eq!(ran(&s.tools), ["/real/a.txt", "/real/a.txt"]);
}

#[tokio::test]
async fn a_read_only_step_is_neither_announced_nor_asked() {
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/real/a.txt"}"#)]),
            says(&["voilà"]),
        ],
        ValidationMode::Sensitive,
    )
    .await;
    run(&s.engine, context("lis a.txt", vec![])).await;
    assert_eq!(ran(&s.tools), ["/real/a.txt"]);
    while let Ok(envelope) = s.events.try_recv() {
        assert!(
            !matches!(
                envelope.event,
                Event::ToolPlan { .. } | Event::PermissionRequest { .. }
            ),
            "{envelope:?}"
        );
    }
}

#[tokio::test]
async fn settings_are_updated_on_the_current_revision_only() {
    let s = setup(Vec::new(), ValidationMode::Sensitive).await;
    let CommandOutcome::PermissionSettings { settings, .. } = s
        .gate
        .try_handle(Command::PermissionSettings)
        .await
        .unwrap()
    else {
        panic!("no settings");
    };
    // « Always allow » on a whole tool that asks for confirmation is refused.
    let whole = PermissionSettings {
        rules: vec![PermissionRule {
            tool: "files.delete".to_owned(),
            argument: None,
            pattern: None,
            effect: Decision::Allow,
        }],
        ..settings.clone()
    };
    assert!(matches!(
        s.gate
            .try_handle(Command::PermissionUpdate { settings: whole })
            .await
            .unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::InvalidArgument { .. }
        }
    ));
    let all = PermissionSettings {
        validation: ValidationMode::All,
        ..settings.clone()
    };
    assert_eq!(
        s.gate
            .try_handle(Command::PermissionUpdate {
                settings: all.clone()
            })
            .await
            .unwrap(),
        CommandOutcome::Accepted
    );
    // A stale copy is refused.
    assert_eq!(
        s.gate
            .try_handle(Command::PermissionUpdate { settings: all })
            .await
            .unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::Conflict { current: 1 }
        }
    );
    assert_eq!(s.saved.0.lock()[0].validation, ValidationMode::All);
}

#[tokio::test]
async fn a_step_after_reading_a_file_names_it_on_the_card() {
    // The model reads a file (text from outside), then asks to delete
    // another: the card says the step may come from what it read
    // (ADR-0030). The read itself, read-only, needs no card.
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/real/notes.txt"}"#)]),
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["d'accord"]),
        ],
        ValidationMode::Sensitive,
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("range mes notes", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    assert_eq!(plan.untrusted_sources, ["files.read"]);
    decide(&s.gate, &plan, UserDecision::Deny, Vec::new()).await;
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), ["/real/notes.txt"]);
}

#[tokio::test]
async fn a_forbidden_folder_is_refused_without_a_question_whatever_the_rules() {
    // Inside a protected folder, mode `all`, allowed by a rule: still
    // refused, and no card waits for an answer (ADR-0028).
    let allow = PermissionRule {
        tool: "files.read".to_owned(),
        argument: None,
        pattern: None,
        effect: Decision::Allow,
    };
    let s = setup_with(
        vec![
            calls(&[("files.read", r#"{"path":"/link/secret/vault/key"}"#)]),
            says(&["ok"]),
        ],
        PermissionSettings {
            rules: vec![allow],
            forbidden_folders: vec!["/real/secret/vault".to_owned()],
            ..settings(ValidationMode::All)
        },
    )
    .await;
    tokio::time::timeout(
        Duration::from_secs(5),
        run(&s.engine, context("lis le coffre", vec![])),
    )
    .await
    .expect("refused at once, no card waits");
    assert_eq!(ran(&s.tools), Vec::<String>::new());
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("forbids"), "{result}");
}

#[tokio::test]
async fn the_data_folder_is_refused_without_a_question() {
    let s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/data/jarvis/config.toml"}"#)]),
            says(&["ok"]),
        ],
        ValidationMode::Off,
    )
    .await;
    // The settings name no protected folder: the data folder still is one.
    let CommandOutcome::PermissionSettings { settings, .. } = s
        .gate
        .try_handle(Command::PermissionSettings)
        .await
        .unwrap()
    else {
        panic!("no settings");
    };
    let none = PermissionSettings {
        protected_folders: Vec::new(),
        forbidden_folders: Vec::new(),
        ..settings
    };
    s.gate
        .try_handle(Command::PermissionUpdate { settings: none })
        .await
        .unwrap();
    run(&s.engine, context("lis la config", vec![])).await;
    assert_eq!(ran(&s.tools), Vec::<String>::new());
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("data folder"), "{result}");
}

#[tokio::test]
async fn the_settings_name_the_data_folder_apart_canonical() {
    // The fake resolver turns `/link` into `/real`: the folder named is the
    // one the gate refuses, not the path it was given.
    let gate = PermissionGate::new(
        EventBus::new(),
        Arc::new(Paths),
        Arc::new(Saved::default()),
        OwnFolders {
            data: "/link/jarvis",
            installation: &[],
        },
        settings(ValidationMode::Sensitive),
        Lang::Fr,
    )
    .unwrap();
    let CommandOutcome::PermissionSettings {
        settings,
        data_folder,
    } = gate.try_handle(Command::PermissionSettings).await.unwrap()
    else {
        panic!("no settings");
    };
    assert_eq!(data_folder, "/real/jarvis");
    assert!(!settings.protected_folders.contains(&data_folder));
}

#[tokio::test]
async fn other_commands_are_given_back() {
    let s = setup(Vec::new(), ValidationMode::Sensitive).await;
    assert!(s.gate.try_handle(Command::SpeechStop).await.is_err());
}

#[tokio::test]
async fn a_rule_that_is_not_a_valid_glob_is_refused() {
    let s = setup(Vec::new(), ValidationMode::Sensitive).await;
    let bad = PermissionSettings {
        rules: vec![PermissionRule {
            tool: "files.read".to_owned(),
            argument: Some("/path".to_owned()),
            pattern: Some("[unclosed".to_owned()),
            effect: Decision::Allow,
        }],
        ..settings(ValidationMode::Sensitive)
    };
    assert!(matches!(
        s.gate
            .try_handle(Command::PermissionUpdate { settings: bad })
            .await
            .unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::InvalidArgument { .. }
        }
    ));
}

#[tokio::test]
async fn a_whole_confirmed_tool_allowed_in_the_file_is_still_asked() {
    // `permissions.toml` is read before the plugins, so before their
    // policies: « always allow » on a whole tool that asks for confirmation
    // must not count once the policy is known (ADR-0007).
    let mut s = setup_with(
        vec![
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["d'accord"]),
        ],
        PermissionSettings {
            rules: vec![PermissionRule {
                tool: "files.delete".to_owned(),
                argument: None,
                pattern: None,
                effect: Decision::Allow,
            }],
            ..settings(ValidationMode::Sensitive)
        },
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("supprime a.txt", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    decide(&s.gate, &plan, UserDecision::Deny, Vec::new()).await;
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), Vec::<String>::new());
}

#[tokio::test]
async fn a_missing_path_argument_runs_nothing() {
    // A tool could fall back on a folder of its own choice: the gate never
    // allows a path it did not see.
    let s = setup(
        vec![calls(&[("files.read", "{}")]), says(&["ok"])],
        ValidationMode::Off,
    )
    .await;
    run(&s.engine, context("lis", vec![])).await;
    assert_eq!(s.tools.calls.lock().len(), 0);
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("/path is missing"), "{result}");
}
