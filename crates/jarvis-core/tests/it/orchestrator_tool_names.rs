//! A tool's name in an answer: the user reads the tool's label in its place,
//! on screen, in the history and by voice, however the model's text is cut.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::mcp;
use crate::support::orchestrator as support;
use crate::support::plugin_host;

use std::sync::Arc;

use fakes::{FakeTools, says};
use jarvis_core::{EventBus, Orchestrator, PluginLink};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    EngineEvent, EngineSurface, Event, EventEnvelope, Lang, PlanId, PluginId, ToolAsk, ToolCall,
    ToolCallId, ToolEffect, ToolLabel, ToolPlan, ToolPolicy, TurnId, TurnStatus, VoiceEvent,
};
use mcp::{FakeLauncher, FakePluginStore};
use support::{
    DrivenEngine, ask, done, setup, setup_engine_on, setup_engine_with_voice, spoken_turn, until,
    until_ended, wake,
};
use tokio::sync::broadcast;

/// The text of the `turn.delta`s of `events`, one by one.
fn deltas(events: &[EventEnvelope]) -> Vec<&str> {
    events
        .iter()
        .filter_map(|envelope| match &envelope.event {
            Event::TurnDelta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

/// The answer the session keeps for its last turn, which the history reads.
fn kept(orchestrator: &Orchestrator) -> String {
    orchestrator.session().turns.pop().expect("a turn").output
}

/// A turn on an engine the test drives, its voice on.
async fn driven() -> (
    Arc<DrivenEngine>,
    Arc<Orchestrator>,
    broadcast::Receiver<EventEnvelope>,
    Arc<MockVoiceLink>,
    TurnId,
) {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, events, voice) = setup_engine_with_voice(engine.clone(), true);
    let turn_id = orchestrator.submit(ask("aide-moi")).await.unwrap();
    (engine, orchestrator, events, voice, turn_id)
}

fn writes(engine: &DrivenEngine, text: &str) {
    engine.send(EngineEvent::TextDelta(text.into()));
}

fn call() -> ToolCall {
    ToolCall {
        id: ToolCallId::new("call-1"),
        plugin_id: PluginId::new("jarvis.files"),
        tool: "files.read".to_owned(),
        arguments: serde_json::json!({}),
        decision: None,
        summary: None,
        label: None,
    }
}

/// The reminders plugin, whose manifest gives its tool a label.
fn reminders() -> plugin_host::Setup {
    let mut plugin = plugin_host::plugin("jarvis.reminders", "reminders", false, Vec::new());
    plugin.manifest.engine = Some(EngineSurface {
        mcp: Vec::new(),
        prepare_cards: false,
        skills: None,
        tools: vec![ToolPolicy {
            name: "reminders.create".to_owned(),
            effect: ToolEffect {
                changes: true,
                reversible: true,
                leaves: false,
                ask: ToolAsk::Never,
            },
            confirm_when: None,
            shallow: false,
            summary: None,
            label: Some(ToolLabel::en_fr("Create a reminder", "Créer un rappel")),
            paths: Vec::new(),
            path_lookup: None,
            ids: Vec::new(),
            always_allow_by: None,
            content_by: None,
            untrusted_output: false,
            hears_request: false,
            mail: None,
            opens: Vec::new(),
            slow: None,
            receipt: None,
            suggestion: None,
            card: Vec::new(),
        }],
    });
    plugin_host::setup(
        FakeLauncher::with(&[]),
        vec![plugin],
        FakePluginStore::default(),
    )
}

#[tokio::test]
async fn a_plugins_tool_is_shown_kept_and_said_by_its_label() {
    for (lang, request, expected) in [
        (
            Lang::Fr,
            "Rappelle-moi le pain.",
            "Je passe par « Créer un rappel ».",
        ),
        (
            Lang::En,
            "Remind me of the bread.",
            "Je passe par “Create a reminder”.",
        ),
    ] {
        let plugins = reminders();
        let mut s = setup(
            vec![says(&["Je passe par remin", "ders.create."])],
            FakeTools::new(&[]),
            true,
        );
        s.orchestrator
            .answer_plugins(&plugins.host, &PluginLink::default());
        let _listener = s.orchestrator.listen().unwrap();
        wake(&s.orchestrator, &mut s.events).await;
        let turn_id = spoken_turn(&mut s, request, lang).await;

        assert_eq!(kept(&s.orchestrator), expected);
        assert_eq!(
            s.voice.spoken(),
            [(turn_id, expected.to_owned(), lang)],
            "the voice says what is shown"
        );
    }
}

#[tokio::test]
async fn a_name_cut_between_deltas_is_shown_whole_and_the_rest_at_once() {
    let (engine, orchestrator, mut events, _voice, turn_id) = driven().await;
    for text in ["Voici", " ui.", "show", " !"] {
        writes(&engine, text);
    }
    engine.send(done(TurnStatus::Done));
    let seen = until_ended(&mut events, &turn_id).await;
    // A delta that waits whole publishes nothing, not an empty text.
    assert_eq!(deltas(&seen), ["Voici", " ", "« Afficher une vue » !"]);
    assert_eq!(kept(&orchestrator), "Voici « Afficher une vue » !");
}

#[tokio::test]
async fn an_empty_text_is_no_first_token() {
    let (engine, _orchestrator, mut events, _voice, turn_id) = driven().await;
    writes(&engine, "");
    engine.send(done(TurnStatus::Done));
    let seen = until_ended(&mut events, &turn_id).await;
    assert_eq!(deltas(&seen), Vec::<&str>::new());
    let Event::TurnEnded { latency, .. } = &seen.last().unwrap().event else {
        panic!("{seen:#?}");
    };
    assert_eq!(latency.first_token_ms, None);
}

#[tokio::test]
async fn what_waits_is_written_before_a_call() {
    for refused in [false, true] {
        let (engine, orchestrator, mut events, _voice, turn_id) = driven().await;
        writes(&engine, "Je passe par ui.show");
        engine.send(if refused {
            EngineEvent::ToolRefused(call())
        } else {
            EngineEvent::ToolUse(call())
        });
        writes(&engine, "Voilà.");
        engine.send(done(TurnStatus::Done));
        let seen = until_ended(&mut events, &turn_id).await;
        assert_eq!(
            deltas(&seen),
            ["Je passe par ", "« Afficher une vue »", "\nVoilà."]
        );
        if !refused {
            let label = seen
                .iter()
                .position(|e| matches!(&e.event, Event::TurnDelta { text } if text.contains('«')));
            let called = seen
                .iter()
                .position(|e| matches!(e.event, Event::ToolCall { .. }));
            assert!(label < called, "{seen:#?}");
        }
        assert_eq!(
            kept(&orchestrator),
            "Je passe par « Afficher une vue »\nVoilà."
        );
    }
}

#[tokio::test]
async fn what_waits_is_written_before_a_plan_is_said() {
    let engine = Arc::new(DrivenEngine::default());
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let orchestrator = setup_engine_on(engine.clone(), voice, bus.clone(), true);
    let turn_id = orchestrator.submit(ask("aide-moi")).await.unwrap();
    writes(&engine, "Je passe par ui.show.");
    until(&mut events, |e| matches!(e.event, Event::TurnDelta { .. })).await;

    // The calls wait for the user's answer: the engine streams nothing.
    bus.publish(
        Some(turn_id),
        Event::ToolPlan {
            plan: ToolPlan {
                id: PlanId::new("plan-1"),
                announcement: "Je vais ranger, je le fais ?".to_owned(),
                calls: Vec::new(),
                untrusted_sources: Vec::new(),
            },
        },
    );
    let seen = until(&mut events, |e| matches!(e.event, Event::TurnDelta { .. })).await;
    assert_eq!(deltas(&seen), ["« Afficher une vue »."]);
}

#[tokio::test]
async fn what_waits_is_written_when_the_turn_fails() {
    let (engine, orchestrator, mut events, _voice, turn_id) = driven().await;
    writes(&engine, "Avec ui.show");
    engine.send(done(TurnStatus::Failed));
    until_ended(&mut events, &turn_id).await;
    assert_eq!(kept(&orchestrator), "Avec « Afficher une vue »");
}

#[tokio::test]
async fn what_waits_is_written_when_the_engine_stops_without_done() {
    let (engine, orchestrator, mut events, _voice, turn_id) = driven().await;
    writes(&engine, "Avec ui.show");
    engine.hang_up();
    until_ended(&mut events, &turn_id).await;
    assert_eq!(kept(&orchestrator), "Avec « Afficher une vue »");
}

#[tokio::test]
async fn what_waits_is_written_when_the_turn_is_interrupted() {
    let (engine, orchestrator, mut events, voice, first) = driven().await;
    writes(&engine, "Avec ui.sh");
    until(&mut events, |e| matches!(e.event, Event::TurnDelta { .. })).await;
    // A new request interrupts the running turn.
    orchestrator.submit(ask("autre chose")).await.unwrap();
    let seen = until_ended(&mut events, &first).await;
    assert_eq!(deltas(&seen), ["ui.sh"]);
    assert_eq!(orchestrator.session().turns[0].output, "Avec ui.sh");
    assert_eq!(voice.spoken(), Vec::new(), "its last words are not spoken");
}

#[tokio::test]
async fn the_end_of_a_sentence_read_counts_the_label() {
    let mut s = setup(
        vec![says(&["Avec ui.sh", "ow. ", "Voilà."])],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    let turn_id = s.orchestrator.submit(ask("aide-moi")).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;

    // « Avec « Afficher une vue ». » ends at 26, « Voilà. » at 33.
    for (index, end) in [(0, 26), (1, 33)] {
        s.voice.emit(VoiceEvent::TtsSentence {
            turn_id: turn_id.clone(),
            index,
        });
        let seen = until(&mut s.events, |e| {
            matches!(e.event, Event::SpeechSentence { .. })
        })
        .await;
        assert_eq!(
            seen.last().unwrap().event,
            Event::SpeechSentence { end: Some(end) }
        );
    }
}
