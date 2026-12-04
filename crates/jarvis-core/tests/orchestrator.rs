//! The orchestrator with the real agent loop: events of a turn, voice,
//! tools, `ui.show`, interruption within 200 ms (spec §6.2) and a new
//! request replacing a running turn.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;

use std::sync::Arc;
use std::time::{Duration, Instant};

use fakes::{Answer, FakeGate, FakeTools, MockChatModel, calls, profile, returns, says, text};
use jarvis_core::{AgentLoop, EventBus, Orchestrator, OrchestratorConfig};
use jarvis_protocol::mock::{MockModelServer, MockVoiceLink};
use jarvis_protocol::{
    AudioDevice, CoreSettings, Event, EventEnvelope, HudView, Lang, ListenState, ModelHealth,
    ModelProfileId, ModelServer, TurnId, TurnStatus, UserInput, VoiceError, VoiceEvent,
    VoiceLevels, VoiceLink, VoiceMode,
};
use tokio::sync::mpsc;

struct Setup {
    orchestrator: Orchestrator,
    events: mpsc::UnboundedReceiver<EventEnvelope>,
    voice: Arc<MockVoiceLink>,
    model: Arc<MockChatModel>,
    tools: Arc<FakeTools>,
}

fn config(voice_output: bool) -> OrchestratorConfig {
    OrchestratorConfig {
        profile: profile(),
        language: Lang::Fr,
        thinking: false,
        time_zone: "Europe/Paris".into(),
        voice_output,
    }
}

fn setup(answers: Vec<Answer>, tools: Arc<FakeTools>, voice_output: bool) -> Setup {
    let model = fakes::model(answers);
    let engine = AgentLoop::new(model.clone(), tools.clone(), FakeGate::allowing());
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let orchestrator =
        Orchestrator::new(Arc::new(engine), voice.clone(), bus, config(voice_output));
    Setup {
        orchestrator,
        events,
        voice,
        model,
        tools,
    }
}

fn ask(text: &str) -> UserInput {
    UserInput::Text { text: text.into() }
}

/// The next event, within 5 s.
async fn next(events: &mut mpsc::UnboundedReceiver<EventEnvelope>) -> EventEnvelope {
    tokio::time::timeout(Duration::from_secs(5), events.recv())
        .await
        .expect("no event")
        .expect("bus closed")
}

/// Events until the `turn.ended` of `turn_id`, included.
async fn until_ended(
    events: &mut mpsc::UnboundedReceiver<EventEnvelope>,
    turn_id: &TurnId,
) -> Vec<EventEnvelope> {
    let mut seen = Vec::new();
    loop {
        let envelope = next(events).await;
        let ended = matches!(envelope.event, Event::TurnEnded { .. })
            && envelope.turn_id.as_ref() == Some(turn_id);
        seen.push(envelope);
        if ended {
            return seen;
        }
    }
}

fn kind(event: &Event) -> &'static str {
    match event {
        Event::TurnStarted { .. } => "started",
        Event::TurnDelta { .. } => "delta",
        Event::ToolCall { .. } => "call",
        Event::ToolResult { .. } => "result",
        Event::UiShow { .. } => "ui",
        Event::TurnEnded { .. } => "ended",
        _ => "other",
    }
}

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
    let turn_id = s.orchestrator.submit(ask("salut")).await;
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

    // Sentence by sentence, without Markdown, in the turn's language.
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
async fn with_the_voice_off_nothing_is_spoken() {
    let mut s = setup(vec![says(&["Bonjour."])], FakeTools::new(&[]), false);
    let turn_id = s.orchestrator.submit(ask("salut")).await;
    until_ended(&mut s.events, &turn_id).await;
    assert_eq!(s.voice.spoken(), []);
}

#[tokio::test]
async fn a_spoken_request_is_answered_in_its_language() {
    let mut s = setup(vec![says(&["Hello."])], FakeTools::new(&[]), true);
    let turn_id = s
        .orchestrator
        .submit(UserInput::Voice {
            text: "hi".into(),
            lang: Lang::En,
        })
        .await;
    until_ended(&mut s.events, &turn_id).await;
    assert_eq!(s.voice.spoken()[0].2, Lang::En);
}

#[tokio::test]
async fn tool_calls_are_relayed_and_kept_in_the_turn() {
    let mut s = setup(
        vec![calls(&[("files.search", "{}")]), says(&["Trouvé."])],
        FakeTools::new(&[("jarvis.files", "files.search", returns("x.docx"))]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("cherche")).await;
    let events = until_ended(&mut s.events, &turn_id).await;
    let kinds: Vec<&str> = events
        .iter()
        .map(|envelope| kind(&envelope.event))
        .collect();
    assert_eq!(kinds, ["started", "call", "result", "delta", "ended"]);
    let turn = s.orchestrator.session().turns.pop().unwrap();
    assert_eq!(turn.tool_calls.len(), 1);
    assert_eq!(turn.tool_results.len(), 1);
    assert_eq!(s.tools.called(), ["files.search"]);
}

#[tokio::test]
async fn ui_show_opens_the_view() {
    let mut s = setup(
        vec![
            calls(&[("ui.show", r#"{"view":"fullscreen"}"#)]),
            says(&["Voilà."]),
        ],
        FakeTools::new(&[]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("plein écran")).await;
    let events = until_ended(&mut s.events, &turn_id).await;
    let kinds: Vec<&str> = events
        .iter()
        .map(|envelope| kind(&envelope.event))
        .collect();
    assert_eq!(kinds, ["started", "call", "ui", "result", "delta", "ended"]);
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
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await;
    // Started, then the first delta: the model is mid-answer.
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    tokio::time::sleep(Duration::from_millis(50)).await;

    let asked = Instant::now();
    s.orchestrator.interrupt(&turn_id).await;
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
    // Stopped at once, and again once the turn ended: a sentence handed
    // over as the token was cancelled is cut too.
    assert_eq!(s.voice.stops(), 2);
    // The partial answer stays, for « non, plutôt… ».
    let turn = s.orchestrator.session().turns.pop().unwrap();
    assert_eq!(turn.output, "Le mail parle de");
    assert_eq!(turn.status, TurnStatus::Interrupted);
}

#[tokio::test]
async fn a_new_request_ends_the_running_turn_first() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Je cherche"])), says(&["D'accord."])],
        FakeTools::new(&[]),
        false,
    );
    let first = s.orchestrator.submit(ask("cherche")).await;
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}

    let second = s.orchestrator.submit(ask("non, plutôt autre chose")).await;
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
        jarvis_protocol::ChatMessage::Assistant { text, .. } if text == "Je cherche")));
}

#[tokio::test]
async fn dropping_the_orchestrator_ends_the_running_turn() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Je"]))],
        FakeTools::new(&[]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("x")).await;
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
    let turn_id = s.orchestrator.submit(ask("x")).await;
    until_ended(&mut s.events, &turn_id).await;
    s.orchestrator.interrupt(&turn_id).await;
    assert!(s.events.try_recv().is_err());
    assert_eq!(
        s.orchestrator.session().turns.pop().unwrap().status,
        TurnStatus::Done
    );
}

#[tokio::test]
async fn the_next_turn_runs_on_the_selected_profile() {
    let mut s = setup(vec![says(&["a"]), says(&["b"])], FakeTools::new(&[]), false);
    let first = s.orchestrator.submit(ask("x")).await;
    until_ended(&mut s.events, &first).await;

    let mut light = profile();
    light.name = ModelProfileId::new("light");
    s.orchestrator.set_profile(light);
    let second = s.orchestrator.submit(ask("y")).await;
    until_ended(&mut s.events, &second).await;

    let models: Vec<String> = s.model.requests().into_iter().map(|r| r.model).collect();
    assert_eq!(models, ["standard", "light"]);
    assert_eq!(s.orchestrator.session().profile.as_str(), "light");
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

#[tokio::test]
async fn voice_output_is_published_and_cut_stops_the_voice() {
    let mut s = setup(Vec::new(), FakeTools::new(&[]), true);
    s.orchestrator.set_voice_output(false).await;
    assert_eq!(
        next(&mut s.events).await.event,
        Event::VoiceOutput { enabled: false }
    );
    assert_eq!(s.voice.stops(), 1);
}

/// A voice that holds each `speak` until the test opens it, to stop a turn
/// while it is handing its sentences over.
#[derive(Default)]
struct HeldVoice {
    inner: MockVoiceLink,
    open: tokio::sync::watch::Sender<bool>,
}

#[async_trait::async_trait]
impl VoiceLink for HeldVoice {
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        self.inner.speak(text, turn_id, lang).await?;
        let mut open = self.open.subscribe();
        open.wait_for(|open| *open).await.expect("voice dropped");
        Ok(())
    }
    async fn stop(&self) {
        self.inner.stop().await;
    }
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        self.inner.set_mode(mode).await
    }
    async fn set_listen_state(&self, state: ListenState) {
        self.inner.set_listen_state(state).await;
    }
    async fn push_to_talk(&self, pressed: bool) {
        self.inner.push_to_talk(pressed).await;
    }
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        self.inner.configure(settings).await
    }
    async fn input_devices(&self) -> Vec<AudioDevice> {
        self.inner.input_devices().await
    }
    async fn report_levels(&self, enabled: bool) {
        self.inner.report_levels(enabled).await;
    }
    fn levels(&self) -> tokio::sync::watch::Receiver<VoiceLevels> {
        self.inner.levels()
    }
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.inner.take_events()
    }
}

#[tokio::test]
async fn no_sentence_is_spoken_after_the_interruption() {
    // Two sentences arrive in one delta; « stop » comes while the first one
    // is handed to the voice.
    let model = fakes::model(vec![Answer::Hang(text(&[
        "Première phrase du résumé. Deuxième phrase du résumé. Et",
    ]))]);
    let engine = AgentLoop::new(model, FakeTools::new(&[]), FakeGate::allowing());
    let voice = Arc::new(HeldVoice::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let orchestrator = Orchestrator::new(Arc::new(engine), voice.clone(), bus, config(true));
    let turn_id = orchestrator.submit(ask("résume")).await;
    while voice.inner.spoken().is_empty() {
        tokio::task::yield_now().await;
    }

    let open_after_stop = async {
        while voice.inner.stops() == 0 {
            tokio::task::yield_now().await;
        }
        voice.open.send_replace(true);
    };
    tokio::join!(orchestrator.interrupt(&turn_id), open_after_stop);
    until_ended(&mut events, &turn_id).await;

    let spoken: Vec<String> = voice
        .inner
        .spoken()
        .into_iter()
        .map(|(_, text, _)| text)
        .collect();
    assert_eq!(spoken, ["Première phrase du résumé."]);
}
