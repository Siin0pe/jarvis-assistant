//! Deleting a folder that is not empty (ADR-0130), through the agent loop and
//! the real gate: off, the settings open on the switch and nothing runs; on,
//! a card asks each time, and « oui, supprime-le » answers it.

use crate::support::fakes;
use crate::support::permissions as support;

use std::sync::Arc;
use std::time::Duration;

use fakes::{calls, context, run, says, text_of};
use jarvis_core::{Cards, SpokenAnswer, StepVerb};
use jarvis_protocol::{
    Command, CommandOutcome, Event, HudView, PermissionReason, PermissionSettings, UserDecision,
};
use support::{Setup, allowing, next_card, ran, settings, setup};

/// A turn that asks to delete the folders `paths`, on `settings`.
async fn deleting(paths: &[&str], settings: PermissionSettings) -> Setup {
    let arguments: Vec<String> = paths
        .iter()
        .map(|path| format!(r#"{{"path":"{path}"}}"#))
        .collect();
    let asked: Vec<(&str, &str)> = arguments
        .iter()
        .map(|arguments| ("files.delete", arguments.as_str()))
        .collect();
    setup(vec![calls(&asked), says(&["ok"])], settings).await
}

/// `settings` with the user's switch on.
fn on(settings: PermissionSettings) -> PermissionSettings {
    PermissionSettings {
        folder_deletion: true,
        ..settings
    }
}

#[tokio::test]
async fn off_the_settings_open_on_the_switch_once_and_nothing_is_asked_or_run() {
    // Two folders in one step, the tool set to « Toujours »: one opening.
    let mut s = deleting(
        &["/real/a/full", "/real/b/full"],
        allowing(&["files.delete"]),
    )
    .await;
    tokio::time::timeout(
        Duration::from_secs(5),
        run(&s.engine, context("supprime ces dossiers", vec![])),
    )
    .await
    .expect("refused at once, no card waits");
    assert_eq!(ran(&s.tools), Vec::<String>::new());
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("Nothing was deleted"), "{result}");
    assert!(
        result.contains("« Supprimer les dossiers remplis »"),
        "{result}"
    );
    let mut shown = Vec::new();
    while let Ok(envelope) = s.events.try_recv() {
        match envelope.event {
            Event::UiShow { view } => shown.push(view),
            Event::PermissionRequest { request } => panic!("asked: {request:?}"),
            _ => {}
        }
    }
    assert_eq!(
        shown,
        [HudView::Settings {
            page: Some("folders".to_owned())
        }]
    );
}

#[tokio::test]
async fn off_after_text_from_outside_the_settings_do_not_open() {
    let mut s = setup(
        vec![
            calls(&[("files.read", r#"{"path":"/real/notes.txt"}"#)]),
            calls(&[("files.delete", r#"{"path":"/real/a/full"}"#)]),
            says(&["ok"]),
        ],
        settings(),
    )
    .await;
    run(&s.engine, context("lis mes notes", vec![])).await;
    assert_eq!(ran(&s.tools), ["/real/notes.txt"]);
    let result = text_of(s.model.requests()[2].messages.last().unwrap());
    assert!(result.contains("Nothing was deleted"), "{result}");
    assert!(
        !result.contains("Supprimer les dossiers remplis"),
        "{result}"
    );
    while let Ok(envelope) = s.events.try_recv() {
        assert!(
            !matches!(envelope.event, Event::UiShow { .. }),
            "{envelope:?}"
        );
    }
}

#[tokio::test]
async fn once_the_user_turns_it_on_the_same_request_is_asked() {
    let mut s = deleting(&["/real/a/full"], settings()).await;
    let outcome = s
        .gate
        .try_handle(Command::PermissionUpdate {
            settings: on(settings()),
        })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert!(s.saved.0.lock()[0].folder_deletion, "recorded");
    let request = context("supprime le dossier a", vec![]);
    let turn_id = request.turn.id.clone();
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, request).await }
    });
    let plan = next_card(&mut s.events).await;
    assert_eq!(plan.calls[0].reason, Some(PermissionReason::DeleteFolder));
    assert_eq!(
        plan.announcement,
        "Je vais supprimer full et tout ce qu'il contient, je le fais ?"
    );
    assert_eq!(
        ran(&s.tools),
        Vec::<String>::new(),
        "nothing before the answer"
    );
    assert_eq!(
        s.gate.confirm_step(&turn_id, StepVerb::Delete, &[]),
        SpokenAnswer::Decided
    );
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), ["/real/a/full"]);
}

#[tokio::test]
async fn a_refusal_deletes_nothing() {
    let mut s = deleting(&["/real/a/full"], on(allowing(&["files.delete"]))).await;
    let request = context("supprime le dossier a", vec![]);
    let turn_id = request.turn.id.clone();
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, request).await }
    });
    next_card(&mut s.events).await;
    assert_eq!(
        s.gate.decide_open(&turn_id, UserDecision::Deny, &[]),
        SpokenAnswer::Decided
    );
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), Vec::<String>::new());
}

#[tokio::test]
async fn turned_off_while_the_card_is_open_a_yes_deletes_nothing() {
    let mut s = deleting(&["/real/a/full"], on(settings())).await;
    let request = context("supprime le dossier a", vec![]);
    let turn_id = request.turn.id.clone();
    let turn = tokio::spawn({
        let engine = Arc::clone(&s.engine);
        async move { run(&engine, request).await }
    });
    next_card(&mut s.events).await;
    let outcome = s
        .gate
        .try_handle(Command::PermissionUpdate {
            settings: settings(),
        })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(
        s.gate.decide_open(&turn_id, UserDecision::AllowOnce, &[]),
        SpokenAnswer::Decided
    );
    turn.await.unwrap();
    assert_eq!(ran(&s.tools), Vec::<String>::new());
    let result = text_of(s.model.requests()[1].messages.last().unwrap());
    assert!(result.contains("Nothing was deleted"), "{result}");
}
