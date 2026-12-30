//! The permission gate (spec §6.6, ADR-0007, ADR-0028, ADR-0084) in the
//! real agent loop, with fake tools that record their calls: a protected
//! folder is asked whatever the tool's permission and allowed this time
//! only; Jarvis's data folder, a refusal or no answer runs nothing; « oui »
//! runs the canonical arguments.

use crate::support::fakes;
use crate::support::permissions as support;

use std::sync::Arc;
use std::time::Duration;

use fakes::{calls, context, refused_by_user, run, says, text_of};
use futures::StreamExt;
use jarvis_core::{EventBus, OwnFolders, PermissionGate};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, CoreSettings, Decision, Engine, Event, Lang,
    NoticeLevel, PermissionReason, PermissionRule, PermissionSettings, PermissionStore,
    PluginEngineSpec, PluginId, StoreError, UserDecision,
};
use support::{
    Paths, Saved, allowing, decide, next_card, policies, ran, settings, setup, setup_with, whole,
};
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn a_protected_folder_is_asked_even_for_a_tool_set_to_always_and_allowed_this_time_only() {
    // « Toujours » on the card: the read runs, and no rule is added, so the
    // same read is asked again (ADR-0028).
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/link/secret/key"}"#)]),
            says(&["ok"]),
            calls(&[("files.read", r#"{"path":"/link/secret/key"}"#)]),
            says(&["ok"]),
        ],
        allowing(&["files.read"]),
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
        allowing(&["files.read"]),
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
        settings(),
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("supprime a.txt", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    // Said by its name, and asked: a card waits for the answer.
    assert_eq!(plan.announcement, "Je vais supprimer a.txt, je le fais ?");
    assert_eq!(plan.calls[0].summary, "Supprimer /real/a.txt");
    // Nothing from outside was read before this step.
    assert_eq!(plan.untrusted_sources, Vec::<String>::new());
    assert_eq!(
        decide(&s.gate, &plan, UserDecision::Deny, Vec::new()).await,
        CommandOutcome::Accepted
    );
    let events = turn.await.unwrap();
    assert_eq!(ran(&s.tools), Vec::<String>::new());
    assert!(refused_by_user(&events), "{events:?}");
}

#[tokio::test]
async fn no_answer_before_the_turn_ends_runs_nothing() {
    let mut s = setup(
        vec![calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)])],
        settings(),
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
        settings(),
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
async fn toujours_records_the_tool_s_permission_once() {
    let mut s = setup(
        vec![
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["fait"]),
            calls(&[("files.delete", r#"{"path":"/real/a.txt"}"#)]),
            says(&["fait"]),
        ],
        settings(),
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
    assert_eq!(saved[0].rules, [whole("files.delete", Decision::Allow)]);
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
        settings(),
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
async fn a_tool_whose_policy_does_not_parse_never_runs() {
    let s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/real/a.txt"}"#)]),
            says(&["voilà"]),
        ],
        settings(),
    )
    .await;
    // A read that asks for confirmation: the manifest's check refuses it, so
    // the gate keeps no rules for it, and a tool it does not know never runs
    // (ADR-0053, ADR-0116).
    let mut tools = policies();
    tools[1].confirm = Some(PermissionReason::DeleteFile);
    s.engine
        .register(PluginEngineSpec {
            plugin_id: PluginId::new("jarvis.files"),
            servers: Vec::new(),
            skills: Vec::new(),
            tools,
        })
        .await
        .unwrap();
    run(&s.engine, context("lis a.txt", vec![])).await;
    assert!(ran(&s.tools).is_empty(), "{:?}", ran(&s.tools));
}

#[tokio::test]
async fn settings_are_updated_on_the_current_revision_only() {
    let s = setup(Vec::new(), settings()).await;
    let CommandOutcome::PermissionSettings { settings, .. } = s
        .gate
        .try_handle(Command::PermissionSettings)
        .await
        .unwrap()
    else {
        panic!("no settings");
    };
    // A rule that names no tool is refused.
    let no_tool = PermissionSettings {
        rules: vec![whole(" files.delete", Decision::Deny)],
        ..settings.clone()
    };
    assert!(matches!(
        s.gate
            .try_handle(Command::PermissionUpdate { settings: no_tool })
            .await
            .unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::InvalidArgument { .. }
        }
    ));
    // « Toujours » on a tool that asks for confirmation is the user's choice.
    let always = PermissionSettings {
        rules: vec![whole("files.delete", Decision::Allow)],
        ..settings.clone()
    };
    assert_eq!(
        s.gate
            .try_handle(Command::PermissionUpdate {
                settings: always.clone()
            })
            .await
            .unwrap(),
        CommandOutcome::Accepted
    );
    // A stale copy is refused.
    assert_eq!(
        s.gate
            .try_handle(Command::PermissionUpdate { settings: always })
            .await
            .unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::Conflict { current: 1 }
        }
    );
    assert_eq!(
        s.saved.0.lock()[0].rules,
        [whole("files.delete", Decision::Allow)]
    );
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
        settings(),
    )
    .await;
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, context("range mes notes", vec![])).await }
    });
    let plan = next_card(&mut s.events).await;
    assert_eq!(plan.untrusted_sources, ["Lire un fichier"]);
    decide(&s.gate, &plan, UserDecision::Deny, Vec::new()).await;
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), ["/real/notes.txt"]);
}

#[tokio::test]
async fn a_forbidden_folder_is_refused_without_a_question_whatever_the_rules() {
    // Inside a protected folder, the tool set to « Toujours »: still
    // refused, and no card waits for an answer (ADR-0028).
    let allow = PermissionRule {
        tool: "files.read".to_owned(),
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
            ..settings()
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
        allowing(&["files.read"]),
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
            models: "/data/jarvis/models",
            installation: &[],
        },
        settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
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
    let s = setup(Vec::new(), settings()).await;
    assert!(s.gate.try_handle(Command::SpeechStop).await.is_err());
}

/// A store whose save always fails, for the notice that says so.
struct FailingStore;

impl PermissionStore for FailingStore {
    fn save(&self, _settings: &PermissionSettings) -> Result<(), StoreError> {
        Err(StoreError::Write("disk full".to_owned()))
    }
}

#[tokio::test]
async fn a_not_saved_notice_follows_a_language_change_on_the_bus() {
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let gate = PermissionGate::new(
        bus.clone(),
        Arc::new(Paths),
        Arc::new(FailingStore),
        OwnFolders {
            data: support::DATA,
            models: support::MODELS,
            installation: &[],
        },
        settings(),
        Arc::new(jarvis_protocol::mock::known_services()),
    )
    .unwrap();
    bus.publish(
        None,
        Event::SettingsChanged {
            settings: CoreSettings {
                language: Lang::En,
                ..CoreSettings::default()
            },
        },
    );
    assert_eq!(
        gate.try_handle(Command::PermissionUpdate {
            settings: allowing(&["files.read"]),
        })
        .await
        .unwrap(),
        CommandOutcome::Accepted
    );
    let mut notice = None;
    while let Ok(envelope) = events.try_recv() {
        if let Event::Notice { notice: found } = envelope.event {
            notice = Some(found);
        }
    }
    let notice = notice.expect("a notice");
    assert_eq!(notice.level, NoticeLevel::Warning);
    assert_eq!(
        notice.text,
        "I could not save the permissions: they apply until Jarvis closes."
    );
}

#[tokio::test]
async fn a_missing_path_argument_runs_nothing() {
    // A tool could fall back on a folder of its own choice: the gate never
    // allows a path it did not see.
    let s = setup(
        vec![calls(&[("files.read", "{}")]), says(&["ok"])],
        allowing(&["files.read"]),
    )
    .await;
    run(&s.engine, context("lis", vec![])).await;
    assert_eq!(s.tools.calls.lock().len(), 0);
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("/path is missing"), "{result}");
}
