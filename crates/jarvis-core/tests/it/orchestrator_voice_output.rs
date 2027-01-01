//! The assistant's voice cut and restored (`voice.output`, EF-14) during an
//! answer, a voice that refuses to speak (the answer goes on in text), and
//! the plan's announcement (« Je vais … ») said before the step runs.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::sync::Arc;

use fakes::{FakeTools, says};
use jarvis_core::EventBus;
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{
    AlwaysOffer, EngineEvent, Event, EventEnvelope, Lang, PlanId, PlannedCall, PluginId, ToolAsk,
    ToolCall, ToolCallId, ToolEffect, ToolPlan, TurnId, TurnStatus,
};
use serde_json::json;
use support::{
    DrivenEngine, ask, done, setup, setup_engine_on, setup_engine_with_voice, until_ended,
};
use tokio::sync::broadcast;

/// Sends `text` and waits until the bus relayed it. The relay publishes a
/// delta before it speaks the sentences the delta completes: once the next
/// delta is seen, those are handled.
async fn feed(engine: &DrivenEngine, events: &mut broadcast::Receiver<EventEnvelope>, text: &str) {
    engine.send(EngineEvent::TextDelta(text.into()));
    support::until(
        events,
        |envelope| matches!(&envelope.event, Event::TurnDelta { text: delta } if delta == text),
    )
    .await;
}

#[tokio::test]
async fn the_voice_back_on_during_an_answer_speaks_only_what_comes_next() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, voice) = setup_engine_with_voice(engine.clone(), false);
    let turn_id = orchestrator.submit(ask("météo")).await.unwrap();

    // The first sentence is complete once the second one starts, and
    // handled once the delta after it is seen.
    feed(&engine, &mut events, "Il fait beau. ").await;
    feed(&engine, &mut events, "Demain").await;
    feed(&engine, &mut events, " matin").await;
    orchestrator.set_voice_output(true).await;
    feed(&engine, &mut events, ", il pleut. Après-demain").await;
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &turn_id).await;

    // The sentence shown while the voice was off is never read.
    let spoken: Vec<String> = voice
        .spoken()
        .into_iter()
        .map(|(_, text, _)| text)
        .collect();
    assert_eq!(spoken, ["Demain matin, il pleut.", "Après-demain"]);
}

#[tokio::test]
async fn a_voice_that_refuses_a_sentence_is_not_asked_again_in_the_turn() {
    let mut s = setup(
        vec![says(&["Un. Deux. Trois."]), says(&["Quatre. Cinq."])],
        FakeTools::new(&[]),
        true,
    );
    s.voice.refuse_speech();
    let first = s.orchestrator.submit(ask("compte")).await.unwrap();
    let events = until_ended(&mut s.events, &first).await;
    // One refusal, then the answer goes on in text.
    assert_eq!(s.voice.refused(), 1);
    assert!(matches!(
        events.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Done,
            ..
        }
    ));

    // The next turn tries the voice again.
    let second = s.orchestrator.submit(ask("encore")).await.unwrap();
    until_ended(&mut s.events, &second).await;
    assert_eq!(s.voice.refused(), 2);
}

/// A tool call of a step.
fn call(id: &str, tool: &str) -> ToolCall {
    ToolCall {
        id: ToolCallId::new(id),
        plugin_id: PluginId::new("jarvis.files"),
        tool: tool.into(),
        arguments: json!({ "path": "a.txt" }),
        decision: None,
        summary: None,
        label: None,
    }
}

/// A plan announced by the permission gate: only plans with a step needing
/// confirmation (`needs_validation`) are read aloud (ADR-0241).
fn plan(announcement: &str, read_only: bool, needs_validation: bool) -> Event {
    let tool = if read_only {
        "files.read"
    } else {
        "files.delete"
    };
    Event::ToolPlan {
        plan: ToolPlan {
            id: PlanId::new("p1"),
            calls: vec![PlannedCall {
                call: call("c1", tool),
                summary: "supprimer a.txt".into(),
                read_only,
                reason: None,
                effect: if read_only {
                    ToolEffect {
                        changes: false,
                        reversible: true,
                        leaves: false,
                        ask: ToolAsk::Never,
                    }
                } else {
                    ToolEffect {
                        changes: true,
                        reversible: true,
                        leaves: false,
                        ask: ToolAsk::Never,
                    }
                },
                needs_validation,
                value: None,
                folder: None,
                always: AlwaysOffer::Never,
                connection: None,
            }],
            announcement: announcement.into(),
            untrusted_sources: Vec::new(),
        },
    }
}

/// A driven turn on a bus the test publishes a plan on, with the mock voice.
struct PlanTurn {
    /// Kept alive to the end: dropping the orchestrator cancels its turn.
    _orchestrator: Arc<jarvis_core::Orchestrator>,
    engine: Arc<DrivenEngine>,
    voice: Arc<MockVoiceLink>,
    bus: EventBus,
    events: broadcast::Receiver<EventEnvelope>,
    turn_id: TurnId,
}

impl PlanTurn {
    /// A turn reading a typed request, its `turn.started` read already.
    async fn start(voice_output: bool) -> Self {
        let engine = Arc::new(DrivenEngine::default());
        let voice = Arc::new(MockVoiceLink::default());
        let bus = EventBus::new();
        let mut events = bus.subscribe();
        let orchestrator =
            setup_engine_on(engine.clone(), voice.clone(), bus.clone(), voice_output);
        let turn_id = orchestrator.submit(ask("supprime a.txt")).await.unwrap();
        let started = support::next(&mut events).await;
        assert_eq!(started.turn_id.as_ref(), Some(&turn_id));
        Self {
            _orchestrator: orchestrator,
            engine,
            voice,
            bus,
            events,
            turn_id,
        }
    }

    /// Announces `event` as this turn's plan and waits until the relay
    /// handled it: `turn.working` comes before it says anything of it.
    async fn announce(&mut self, event: Event) {
        self.bus.publish(Some(self.turn_id.clone()), event);
        support::until(&mut self.events, |envelope| {
            matches!(&envelope.event, Event::TurnWorking)
        })
        .await;
    }

    /// Ends the turn and returns what the voice said.
    async fn end(mut self) -> Vec<(TurnId, String, Lang)> {
        self.engine.send(done(TurnStatus::Done));
        until_ended(&mut self.events, &self.turn_id).await;
        self.voice.spoken()
    }
}

#[tokio::test]
async fn a_plan_asking_confirmation_is_said_and_ended_at_once() {
    let mut turn = PlanTurn::start(true).await;
    turn.announce(plan("Je vais supprimer a.txt, je le fais ?", false, true))
        .await;
    support::eventually(|| turn.voice.ended().len() == 1).await;
    // Under an id of its own, so its end is told while the turn waits.
    let ended = turn.voice.ended().remove(0);
    assert_ne!(ended, turn.turn_id);
    assert_eq!(
        turn.end().await,
        [(
            ended,
            "Je vais supprimer a.txt, je le fais ?".to_owned(),
            Lang::Fr
        )]
    );
}

#[tokio::test]
async fn an_allowed_plan_without_confirmation_is_not_spoken() {
    let mut turn = PlanTurn::start(true).await;
    turn.announce(plan("Je vais écrire a.txt.", false, false))
        .await;
    assert_eq!(turn.end().await, Vec::new());
}

#[tokio::test]
async fn a_confirmation_plan_is_said_after_an_answer_left_a_code_block_open() {
    let mut turn = PlanTurn::start(true).await;
    let turn_id = turn.turn_id.clone();
    // The answer opens a code block and never closes it (a lost tail): the
    // filter that reads the answer stays inside the block for the rest of
    // the turn.
    feed(
        &turn.engine,
        &mut turn.events,
        "Voici le code :\n```rust\nlet x = 1; ",
    )
    .await;
    // The next step asks confirmation: « Je vais … » is Jarvis's own
    // sentence, so the answer's open block must not mute it.
    // The marks a quoted value carries are still not read, and the question
    // says that a part is not.
    turn.announce(plan(
        "Je vais supprimer **a.txt**, je le fais ?",
        false,
        true,
    ))
    .await;
    // What came before the block was said too; the code never is.
    let spoken = turn.end().await;
    assert_eq!(spoken[0], (turn_id, "Voici le code :".to_owned(), Lang::Fr));
    let texts: Vec<&str> = spoken.iter().map(|said| said.1.as_str()).collect();
    assert_eq!(
        texts,
        [
            "Voici le code :",
            "Je vais supprimer a.txt, je le fais ? \
             Une partie n'est pas lue : réponds à l'écran."
        ]
    );
}

#[tokio::test]
async fn with_the_voice_off_a_plan_says_nothing() {
    let mut turn = PlanTurn::start(false).await;
    // The relay handled the plan (`announce` waits for `turn.working`): a
    // voice that was on would have said it.
    turn.announce(plan("Je vais supprimer a.txt, je le fais ?", false, true))
        .await;
    assert_eq!(turn.end().await, Vec::new());
}

#[tokio::test]
async fn a_read_only_plan_with_no_announcement_says_nothing() {
    let mut turn = PlanTurn::start(true).await;
    turn.announce(plan("", true, false)).await;
    assert_eq!(turn.end().await, Vec::new());
}

#[tokio::test]
async fn each_confirmation_plan_of_the_turn_is_said_once() {
    let mut turn = PlanTurn::start(true).await;
    let turn_id = turn.turn_id.clone();
    turn.announce(plan("Je vais supprimer a.txt, je le fais ?", false, true))
        .await;
    support::eventually(|| turn.voice.spoken().len() == 1).await;

    // A second step asking confirmation, long after the wait's window: the
    // relay still follows the bus for the turn's plans.
    turn.engine
        .send(EngineEvent::ToolUse(call("c2", "files.delete")));
    support::until(&mut turn.events, |envelope| {
        matches!(&envelope.event, Event::ToolCall { .. })
    })
    .await;
    turn.bus.publish(
        Some(turn_id.clone()),
        plan("Je vais écrire b.txt, je le fais ?", false, true),
    );
    support::eventually(|| turn.voice.spoken().len() == 2).await;

    let texts: Vec<String> = turn
        .end()
        .await
        .into_iter()
        .map(|(_, text, _)| text)
        .collect();
    assert_eq!(
        texts,
        [
            "Je vais supprimer a.txt, je le fais ?",
            "Je vais écrire b.txt, je le fais ?"
        ]
    );
}
