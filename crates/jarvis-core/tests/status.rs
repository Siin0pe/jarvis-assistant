//! `status` (JAR-138): each field read from the part that owns it, and the
//! states only the bus carries kept as they pass, those published before
//! the board follows the bus included.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;
use std::time::Duration;

use fakes::{Answer, FakeTools, says, text};
use jarvis_core::{Delivery, EventBus, StatusBoard};
use jarvis_protocol::{
    Command, CommandOutcome, CoreStatus, Event, ListenState, ModelHealth, ModelProfileId,
    NoticeLevel, PermissionRequest, PlanId, PluginId, ToolPlan, UpdateState, VoiceHealth,
    VoiceMode,
};
use support::{FakeCards, ask, next, setup, until_ended};

/// Reads `status` until `done` holds, for 5 s at most: the board applies
/// the bus's events in its own task.
async fn status_once(board: &StatusBoard, done: impl Fn(&CoreStatus) -> bool) -> CoreStatus {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let status = board.status();
            if done(&status) {
                return status;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("status never reached the state")
}

#[tokio::test]
async fn status_reads_the_orchestrator_and_the_cards() {
    let mut s = setup(vec![Answer::Hang(text(&["Je"]))], FakeTools::new(&[]), true);
    let cards = Arc::new(FakeCards::default());
    let bus = EventBus::new();
    let board = StatusBoard::new(&bus, Arc::clone(&s.orchestrator), cards.clone());

    // Before any request: no conversation shown, nothing running.
    let status = board.status();
    assert_eq!(status.listen, ListenState::Idle);
    assert_eq!(status.voice_mode, VoiceMode::Listen);
    assert!(status.voice_output);
    assert_eq!(status.session_id, None);
    assert_eq!(status.active_turn, None);
    assert_eq!(status.profile, ModelProfileId::new("standard"));
    assert!(status.pending_requests.is_empty());

    let turn_id = s.orchestrator.submit(ask("x")).await;
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    let card = PermissionRequest {
        plan: ToolPlan {
            id: PlanId::new("p1"),
            calls: Vec::new(),
            announcement: "Je vais supprimer a.txt.".into(),
            untrusted_sources: Vec::new(),
        },
    };
    cards.pending.lock().push(card.clone());

    let status = board.status();
    assert_eq!(status.active_turn, Some(turn_id.clone()));
    assert_eq!(
        status.session_id,
        Some(s.orchestrator.session().id),
        "the conversation of the running turn"
    );
    assert_eq!(status.pending_requests, [card]);

    s.orchestrator.interrupt(&turn_id).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    assert_eq!(board.status().active_turn, None);
}

#[tokio::test]
async fn status_answers_the_status_command_only() {
    let s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let board = StatusBoard::new(
        &EventBus::new(),
        Arc::clone(&s.orchestrator),
        Arc::new(FakeCards::default()),
    );
    let outcome = board.try_handle(Command::Status).unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Status {
            core: board.status()
        }
    );
    assert_eq!(
        board.try_handle(Command::ProfileList),
        Err(Command::ProfileList)
    );
}

#[tokio::test]
async fn status_keeps_the_states_the_bus_carries() {
    let s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let bus = EventBus::new();
    let board = StatusBoard::new(
        &bus,
        Arc::clone(&s.orchestrator),
        Arc::new(FakeCards::default()),
    );

    // Before any event: nothing reported yet.
    let status = board.status();
    assert_eq!(status.model, ModelHealth::Stopped);
    assert_eq!(status.voice, None);
    assert_eq!(status.theme, None);
    assert_eq!(
        status.update,
        UpdateState::UpToDate {
            checked_at_ms: None
        }
    );
    assert!(status.notices.is_empty());

    // Published before the board follows: kept all the same.
    bus.publish(
        None,
        Event::ModelHealth {
            health: ModelHealth::Ready,
        },
    );
    let _follows = board.follow().unwrap();
    assert!(board.follow().is_none(), "one task only");
    bus.publish(
        None,
        Event::VoiceHealth {
            health: VoiceHealth::NoDevice,
        },
    );
    bus.publish(
        None,
        Event::ThemeChanged {
            plugin_id: Some(PluginId::new("jarvis.mail")),
        },
    );
    bus.publish(
        None,
        Event::UpdateState {
            state: UpdateState::Checking,
        },
    );
    bus.notify(NoticeLevel::Warning, "un".into(), Delivery::Shown);
    let closed = bus.notify_turn(None, NoticeLevel::Info, "deux".into(), Delivery::Shown);

    let status = status_once(&board, |status| status.notices.len() == 2).await;
    assert_eq!(status.model, ModelHealth::Ready);
    assert_eq!(status.voice, Some(VoiceHealth::NoDevice));
    assert_eq!(status.theme, Some(PluginId::new("jarvis.mail")));
    assert_eq!(status.update, UpdateState::Checking);

    bus.publish(None, Event::NoticeClosed { id: closed });
    let status = status_once(&board, |status| status.notices.len() == 1).await;
    assert_eq!(status.notices[0].text, "un");
}
