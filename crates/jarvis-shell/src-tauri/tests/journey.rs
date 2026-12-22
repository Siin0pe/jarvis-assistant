//! The HUD's first real journey, on Jarvis as the shell assembles
//! it, through [`Jarvis::handle`], the function behind the HUD's `command`,
//! with a fake llama-server: a typed request streams its answer word by
//! word, an interruption ends it mid-answer, a typed « oui » or « non »
//! answers an open card instead of starting a turn, and a request made
//! while the model loads is refused as `model_unavailable`.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failed unwrap is a failed test"
)]

#[path = "support/fake_llama.rs"]
mod fake_llama;
#[path = "support/port.rs"]
mod port;
#[path = "support/shell.rs"]
mod shell;

use std::fs;
use std::time::{Duration, Instant};

use fake_llama::{AFTER_TOOL, ANSWER, FakeLlama, SLOW_WORDS};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, EventEnvelope, HudView, ModelHealth, TurnId,
    TurnStatus, UserDecision,
};
use jarvis_shell_lib::Jarvis;
use shell::{Setup, assemble, assemble_with, setup, until_health};
use tokio::sync::broadcast::Receiver;

/// Jarvis started on the fake model, and its bus.
async fn ready(setup: &Setup) -> (Jarvis, Receiver<EventEnvelope>) {
    let jarvis = assemble(setup).unwrap();
    let mut events = jarvis.bus().subscribe();
    jarvis.start().await.unwrap();
    until_health(&mut events, &ModelHealth::Ready).await;
    (jarvis, events)
}

/// Types `text` in the HUD.
async fn submit(jarvis: &Jarvis, text: &str) -> CommandOutcome {
    jarvis
        .handle(Command::TurnSubmit {
            text: text.to_owned(),
        })
        .await
        .unwrap()
}

/// Types `text`, which starts a turn.
async fn started(jarvis: &Jarvis, text: &str) -> TurnId {
    match submit(jarvis, text).await {
        CommandOutcome::TurnStarted { turn_id } => turn_id,
        other => panic!("no turn started: {other:?}"),
    }
}

/// The events of `turn_id` up to the first one `wanted` picks, included,
/// within 10 s.
async fn turn_until(
    events: &mut Receiver<EventEnvelope>,
    turn_id: &TurnId,
    wanted: impl Fn(&Event) -> bool,
) -> Vec<Event> {
    let mut seen = Vec::new();
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let envelope = events.recv().await.unwrap();
            if envelope.turn_id.as_ref() != Some(turn_id) {
                continue;
            }
            let found = wanted(&envelope.event);
            seen.push(envelope.event);
            if found {
                break;
            }
        }
    })
    .await
    .expect("the turn's event never came");
    seen
}

fn ended(event: &Event) -> bool {
    matches!(event, Event::TurnEnded { .. })
}

fn text_of(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            Event::TurnDelta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn status_of(events: &[Event]) -> Option<TurnStatus> {
    events.iter().find_map(|event| match event {
        Event::TurnEnded { status, .. } => Some(*status),
        _ => None,
    })
}

#[tokio::test]
async fn the_journey_reports_the_machine_with_the_catalogues_tiers() {
    let setup = setup();
    let (jarvis, _events) = ready(&setup).await;

    let outcome = jarvis.handle(Command::OnboardingGet).await.unwrap();

    let CommandOutcome::Onboarding { onboarding } = outcome else {
        panic!("no onboarding state: {outcome:?}");
    };
    let machine = onboarding.machine.expect("the machine was read at start");
    // CI has no NVIDIA card; a developer's machine may have one. Either way
    // the proposal comes from `models.lock`'s catalogue, never a list of
    // the journey's own.
    assert!(
        machine.proposed_profile.is_some(),
        "the catalogue's tiers are not wired: {machine:?}"
    );
    assert_eq!(machine.driver_minimum, 580);
    jarvis.stop().await;
}

#[tokio::test]
async fn a_typed_request_streams_its_answer_delta_by_delta() {
    let setup = setup();
    let (jarvis, mut events) = ready(&setup).await;
    let turn_id = started(&jarvis, "Bonjour").await;
    let seen = turn_until(&mut events, &turn_id, ended).await;
    let deltas = seen
        .iter()
        .filter(|event| matches!(event, Event::TurnDelta { .. }))
        .count();
    assert_eq!(deltas, ANSWER.len(), "{seen:?}");
    assert_eq!(text_of(&seen), ANSWER.concat());
    assert_eq!(status_of(&seen), Some(TurnStatus::Done));
    jarvis.stop().await;
}

#[tokio::test]
async fn an_interruption_ends_the_answer_mid_stream() {
    let setup = setup();
    let (jarvis, mut events) = ready(&setup).await;
    let turn_id = started(&jarvis, "Raconte une longue histoire").await;
    let before = turn_until(&mut events, &turn_id, |event| {
        matches!(event, Event::TurnDelta { .. })
    })
    .await;

    let asked = Instant::now();
    let outcome = jarvis
        .handle(Command::TurnInterrupt {
            turn_id: turn_id.clone(),
        })
        .await
        .unwrap();
    // `turn.interrupt` returns once `turn.ended` is published. The 200 ms
    // of spec §6.2 are the orchestrator's tests'; here the bound only sits
    // far from a cancel that does not work, which waits for the fake's
    // 10 s answer, and far from a loaded CI runner (AGENTS.md).
    let took = asked.elapsed();
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert!(took < Duration::from_secs(2), "{took:?}");

    let after = turn_until(&mut events, &turn_id, ended).await;
    assert_eq!(status_of(&after), Some(TurnStatus::Interrupted));
    // Cut mid-answer: the fake streams SLOW_WORDS words, one per SLOW_PACE.
    let text = text_of(&before) + &text_of(&after);
    assert!(text.starts_with("mot0 "), "{text}");
    assert!(!text.contains(&format!("mot{} ", SLOW_WORDS - 1)), "{text}");
    jarvis.stop().await;
}

/// `ui.show` set to « Demander »: the fake model's call opens a card.
fn ask_for_views(setup: &Setup) {
    fs::write(
        setup.data.permissions_file(),
        "revision = 0\nprotectedFolders = []\n\
         [[rules]]\ntool = \"ui.show\"\neffect = \"ask\"\n",
    )
    .unwrap();
}

/// Opens a card on a fresh Jarvis, answers it by typing `word`, and gives
/// the turn's events up to its end.
async fn answer_card(word: &str) -> Vec<Event> {
    let setup = setup();
    ask_for_views(&setup);
    let (jarvis, mut events) = ready(&setup).await;
    let turn_id = started(&jarvis, "Montre le plein écran").await;
    turn_until(&mut events, &turn_id, |event| {
        matches!(event, Event::PermissionRequest { .. })
    })
    .await;

    assert_eq!(submit(&jarvis, word).await, CommandOutcome::Accepted);
    let seen = turn_until(&mut events, &turn_id, ended).await;
    // The answer started no turn: the same one ends.
    assert!(
        !seen
            .iter()
            .any(|event| matches!(event, Event::TurnStarted { .. })),
        "{seen:?}"
    );
    assert_eq!(status_of(&seen), Some(TurnStatus::Done));
    assert_eq!(jarvis.orchestrator().session().turns.len(), 1);
    jarvis.stop().await;
    seen
}

fn decided(events: &[Event]) -> Option<UserDecision> {
    events.iter().find_map(|event| match event {
        Event::PermissionDecision { decision, .. } => Some(*decision),
        _ => None,
    })
}

fn shown(events: &[Event]) -> bool {
    events.iter().any(|event| {
        matches!(
            event,
            Event::UiShow {
                view: HudView::Fullscreen
            }
        )
    })
}

#[tokio::test]
async fn a_typed_oui_answers_the_open_card_instead_of_starting_a_turn() {
    let seen = answer_card("Oui").await;
    assert_eq!(decided(&seen), Some(UserDecision::AllowOnce));
    // The call ran, then the same turn answered.
    assert!(shown(&seen), "{seen:?}");
    assert_eq!(text_of(&seen), AFTER_TOOL);
}

#[tokio::test]
async fn a_typed_non_refuses_the_open_card() {
    let seen = answer_card("non").await;
    assert_eq!(decided(&seen), Some(UserDecision::Deny));
    assert!(!shown(&seen), "{seen:?}");
    // The model read the refusal.
    // The core's words, never the model's (`fake_llama`).
    assert_eq!(text_of(&seen), "D'accord, je ne le fais pas.");
}

#[tokio::test]
async fn a_request_while_the_model_loads_is_refused_as_unavailable() {
    let setup = setup();
    let jarvis = std::sync::Arc::new(
        assemble_with(
            &setup,
            FakeLlama {
                loading: true,
                ..FakeLlama::default()
            },
        )
        .unwrap(),
    );
    let mut events = jarvis.bus().subscribe();
    // The start waits for a `/health` that never says ready.
    let starting = tokio::spawn({
        let jarvis = std::sync::Arc::clone(&jarvis);
        async move { jarvis.start().await }
    });
    until_health(&mut events, &ModelHealth::Starting).await;

    // A « oui » with no turn running is a request too, refused the same way.
    for text in ["Bonjour", "oui"] {
        assert_eq!(
            submit(&jarvis, text).await,
            CommandOutcome::Rejected {
                error: CommandError::ModelUnavailable
            },
            "{text}"
        );
    }
    starting.abort();
    jarvis.stop().await;
}
