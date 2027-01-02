//! The orchestrator with the real agent loop: events of a turn, voice,
//! tools, `ui.show`, interruption within 200 ms (spec §6.2) and a new
//! request replacing a running turn.

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::time::{Duration, Instant};

use fakes::{Answer, FakeTools, calls, profile, returns, says, text, text_of, told};
use futures::stream::{self, BoxStream, StreamExt};
use jarvis_protocol::mock::MockModelServer;
use jarvis_protocol::{
    ChatMessage, CommandError, Engine, EngineError, EngineEvent, Event, HudView, Lang, ModelHealth,
    ModelServer, PluginEngineSpec, PluginId, PluginNoticeMessage, TurnContext, TurnId, TurnStatus,
};
use support::{NOW_MS, ask, kind, next, setup, setup_engine_with_voice, until_ended};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

#[tokio::test]
async fn a_turn_publishes_its_events_and_speaks_its_sentences() {
    let mut s = setup(
        vec![says(&[
            "Bonjour. ",
            "Le fichier **rapport.docx** est prêt.",
        ])],
        FakeTools::new(&[]),
        true,
    );
    let turn_id = s.orchestrator.submit(ask("salut")).await.unwrap();
    let events = until_ended(&mut s.events, &turn_id).await;

    let kinds: Vec<&str> = events
        .iter()
        .map(|envelope| kind(&envelope.event))
        .collect();
    assert_eq!(kinds, ["started", "delta", "delta", "ended"]);
    // Every event carries the turn (ENF-10), in order.
    assert!(
        events
            .iter()
            .all(|envelope| envelope.turn_id.as_ref() == Some(&turn_id))
    );
    assert!(events.windows(2).all(|pair| pair[0].seq < pair[1].seq));
    let Event::TurnEnded {
        status, latency, ..
    } = &events[3].event
    else {
        panic!("{events:?}");
    };
    assert_eq!(*status, TurnStatus::Done);
    assert!(latency.first_token_ms.is_some());

    // Sentence by sentence, without Markdown, in the configured language.
    let spoken: Vec<(String, Lang)> = s
        .voice
        .spoken()
        .into_iter()
        .map(|(_, text, lang)| (text, lang))
        .collect();
    assert_eq!(
        spoken,
        [
            ("Bonjour.".to_owned(), Lang::Fr),
            ("Le fichier rapport.docx est prêt.".to_owned(), Lang::Fr)
        ]
    );

    let session = s.orchestrator.session();
    let turn = session.turns.last().unwrap();
    assert_eq!(
        turn.output,
        "Bonjour. Le fichier **rapport.docx** est prêt."
    );
    assert_eq!(turn.status, TurnStatus::Done);
}

#[tokio::test]
async fn the_time_and_the_system_come_from_the_application() {
    // The clock of the tests is stopped at NOW_MS; the configuration says
    // `freebsd`: the core reads neither the clock nor the system.
    let mut s = setup(vec![says(&["Bonjour."])], FakeTools::new(&[]), false);
    let turn_id = s
        .orchestrator
        .submit(ask("quelle heure est-il ?"))
        .await
        .unwrap();
    until_ended(&mut s.events, &turn_id).await;

    let session = s.orchestrator.session();
    assert_eq!(
        session.created_at_ms,
        jarvis_protocol::Timestamp::new(NOW_MS)
    );
    assert_eq!(
        session.turns[0].started_at_ms,
        jarvis_protocol::Timestamp::new(NOW_MS)
    );
    assert_eq!(
        session.turns[0].ended_at_ms,
        Some(jarvis_protocol::Timestamp::new(NOW_MS))
    );
    let system = text_of(&s.model.requests()[0].messages[0]);
    let told = told(&s.model.requests()[0]);
    assert!(
        told.contains("Friday 2026-12-04 09:30 (UTC+01:00)"),
        "{told}"
    );
    assert!(system.contains("(freebsd)"), "{system}");
}

#[tokio::test]
async fn with_the_voice_off_nothing_is_spoken() {
    let mut s = setup(vec![says(&["Bonjour."])], FakeTools::new(&[]), false);
    let turn_id = s.orchestrator.submit(ask("salut")).await.unwrap();
    let events = until_ended(&mut s.events, &turn_id).await;
    assert_eq!(s.voice.spoken(), []);
    // The answer is shown all the same.
    assert!(
        events.iter().any(|envelope| envelope.event
            == Event::TurnDelta {
                text: "Bonjour.".into()
            }),
        "{events:?}"
    );
}

#[tokio::test]
async fn tool_calls_are_relayed_and_kept_in_the_turn() {
    let mut s = setup(
        vec![calls(&[("files.search", "{}")]), says(&["Trouvé."])],
        FakeTools::new(&[("jarvis.files", "files.search", returns("x.docx"))]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("cherche")).await.unwrap();
    let events = until_ended(&mut s.events, &turn_id).await;
    let kinds: Vec<&str> = events
        .iter()
        .map(|envelope| kind(&envelope.event))
        .collect();
    assert_eq!(
        kinds,
        ["started", "working", "call", "result", "delta", "ended"]
    );
    let turn = s.orchestrator.session().turns.pop().unwrap();
    assert_eq!(turn.tool_calls.len(), 1);
    assert_eq!(turn.tool_results.len(), 1);
    assert_eq!(s.tools.called(), ["files.search"]);
}

#[tokio::test]
async fn the_text_after_a_tool_call_starts_on_a_new_line() {
    let mut before = text(&["Voyons voir."]);
    before.push(fakes::finished(
        jarvis_protocol::FinishReason::ToolCalls,
        vec![jarvis_protocol::RequestedToolCall {
            id: "m0".to_owned(),
            name: "files.search".to_owned(),
            arguments: "{}".to_owned(),
        }],
    ));
    let mut s = setup(
        vec![Answer::Events(before), says(&["Trouvé."])],
        FakeTools::new(&[("jarvis.files", "files.search", returns("x.docx"))]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("cherche")).await.unwrap();
    let events = until_ended(&mut s.events, &turn_id).await;
    let deltas: String = events
        .iter()
        .filter_map(|envelope| match &envelope.event {
            Event::TurnDelta { text } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(deltas, "Voyons voir.\nTrouvé.");
    let turn = s.orchestrator.session().turns.pop().unwrap();
    assert_eq!(turn.output, "Voyons voir.\nTrouvé.");
}

#[tokio::test]
async fn ui_show_opens_the_view() {
    let mut s = setup(
        vec![
            calls(&[("ui.show", r#"{"view":"large"}"#)]),
            says(&["Voilà."]),
        ],
        FakeTools::new(&[]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("plein écran")).await.unwrap();
    let events = until_ended(&mut s.events, &turn_id).await;
    let kinds: Vec<&str> = events
        .iter()
        .map(|envelope| kind(&envelope.event))
        .collect();
    assert_eq!(
        kinds,
        [
            "started", "working", "call", "ui", "result", "delta", "ended"
        ]
    );
    assert!(events.iter().any(|envelope| envelope.event
        == Event::UiShow {
            view: HudView::Fullscreen
        }));
}

#[tokio::test]
async fn interrupts_the_real_loop_within_200_ms() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Le mail parle de"]))],
        FakeTools::new(&[]),
        true,
    );
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    // Started, then the first delta: the model is mid-answer.
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    tokio::time::sleep(Duration::from_millis(50)).await;

    let asked = Instant::now();
    s.orchestrator.interrupt(&turn_id).await.unwrap();
    let ended = until_ended(&mut s.events, &turn_id).await;
    let took = asked.elapsed();

    assert!(took < Duration::from_millis(200), "interrupted in {took:?}");
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    // Stopped once (`stop_turn` keeps the interrupted turn silent until its
    // task drains, without a second stop that would cut the next turn).
    assert_eq!(s.voice.stops(), 1);
    // The partial answer stays, for « non, plutôt… ».
    let turn = s.orchestrator.session().turns.pop().unwrap();
    assert_eq!(turn.output, "Le mail parle de");
    assert_eq!(turn.status, TurnStatus::Interrupted);
}

#[tokio::test]
async fn a_new_request_ends_the_running_turn_first() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Il cherche"])), says(&["D'accord."])],
        FakeTools::new(&[]),
        false,
    );
    let first = s.orchestrator.submit(ask("cherche")).await.unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}

    let second = s
        .orchestrator
        .submit(ask("non, plutôt autre chose"))
        .await
        .unwrap();
    let ended = until_ended(&mut s.events, &first).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    // The next event is the new turn's start: never two turns at once.
    let started = next(&mut s.events).await;
    assert_eq!(started.turn_id, Some(second.clone()));
    assert!(matches!(started.event, Event::TurnStarted { .. }));
    until_ended(&mut s.events, &second).await;

    // The second request sees the first one's partial answer.
    let history = &s.model.requests()[1].messages;
    assert!(history.iter().any(|message| matches!(message,
        ChatMessage::Assistant { text, .. } if text == "Il cherche")));
}

#[tokio::test]
async fn dropping_the_orchestrator_ends_the_running_turn() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Il"]))],
        FakeTools::new(&[]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("x")).await.unwrap();
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    drop(s.orchestrator);
    let ended = until_ended(&mut s.events, &turn_id).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
}

#[tokio::test]
async fn interrupting_a_finished_turn_changes_nothing() {
    let mut s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let turn_id = s.orchestrator.submit(ask("x")).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;
    s.orchestrator.interrupt(&turn_id).await.unwrap();
    assert!(s.events.try_recv().is_err());
    assert_eq!(
        s.orchestrator.session().turns.pop().unwrap().status,
        TurnStatus::Done
    );
}

#[tokio::test]
async fn interrupting_a_turn_never_issued_is_refused() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    let unknown = TurnId::new("t-unknown");
    assert_eq!(
        s.orchestrator.interrupt(&unknown).await,
        Err(CommandError::UnknownTurn { turn_id: unknown })
    );
}

#[tokio::test]
async fn relays_the_model_server_states() {
    let mut s = setup(Vec::new(), FakeTools::new(&[]), false);
    let server = MockModelServer::default();
    let relay = s.orchestrator.relay_model_health(&server);

    assert_eq!(
        next(&mut s.events).await.event,
        Event::ModelHealth {
            health: ModelHealth::Stopped
        }
    );
    server.start(&profile()).await.unwrap();
    assert_eq!(
        next(&mut s.events).await.event,
        Event::ModelHealth {
            health: ModelHealth::Ready
        }
    );
    drop(server);
    tokio::time::timeout(Duration::from_secs(5), relay)
        .await
        .expect("the relay outlived the server")
        .unwrap();
}

/// An engine whose stream panics when read: a bug in the turn's task. It
/// keeps the turn's token, to see whether the turn was cancelled.
#[derive(Default)]
struct Panicking {
    cancel: parking_lot::Mutex<Option<CancellationToken>>,
}

#[async_trait::async_trait]
impl Engine for Panicking {
    fn run_turn(
        &self,
        _context: TurnContext,
        cancel: CancellationToken,
    ) -> BoxStream<'static, EngineEvent> {
        *self.cancel.lock() = Some(cancel);
        stream::poll_fn(|_| panic!("a bug in the turn")).boxed()
    }

    async fn register(&self, _plugin: PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }

    async fn unregister(&self, _plugin_id: &PluginId) {}

    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

#[tokio::test]
async fn a_panic_in_the_turn_still_ends_it() {
    let engine = std::sync::Arc::new(Panicking::default());
    let (orchestrator, mut events, voice) = setup_engine_with_voice(engine.clone(), true);
    let turn_id = orchestrator.submit(ask("x")).await.unwrap();
    let ended = until_ended(&mut events, &turn_id).await;
    let Event::TurnEnded { status, error, .. } = &ended.last().unwrap().event else {
        panic!("{ended:?}");
    };
    assert_eq!(*status, TurnStatus::Failed);
    assert_eq!(
        error.as_deref(),
        Some("the turn stopped on an internal error")
    );
    assert_eq!(orchestrator.session().turns[0].status, TurnStatus::Failed);
    // The engine's work (model request, tools) is cancelled too.
    let cancel = engine.cancel.lock().clone().unwrap();
    assert!(cancel.is_cancelled());
    // The voice too: what comes next is another speech.
    assert_eq!(voice.ended(), [turn_id]);
    // The orchestrator goes on: the next turn starts after it.
    let next_turn = orchestrator.submit(ask("y")).await.unwrap();
    until_ended(&mut events, &next_turn).await;
}
