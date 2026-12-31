//! `listen.wake` while Jarvis speaks: silences the voice first, interrupts
//! the running turn unless a confirmation card waits, keeps a late
//! `tts.ended` from reopening an answer window, never deadlocks against a
//! turn changing `pushToTalk`, and cuts nothing when the microphone is closed.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use fakes::{Answer, FakeGate, FakeTools, calls, says, text};
use jarvis_core::{
    AgentLoop, EventBus, Memory, Orchestrator, OrchestratorPorts, RegisteredTool, SessionManager,
    SettingsLink, ToolExecutor,
};
use jarvis_protocol::mock::{MockMemoryStore, MockSessionStore, MockSettingsStore, MockVoiceLink};
use jarvis_protocol::{
    AudioDevice, Command, CommandError, CommandOutcome, CoreSettings, EngineError, Event, Lang,
    ListenState, PermissionRequest, PlanId, PluginEngineSpec, PluginId, PluginNoticeMessage,
    ToolCall, ToolContent, ToolOutcome, ToolPlan, ToolResult, ToolSpec, TurnId, TurnStatus,
    VoiceError, VoiceEvent, VoiceInfo, VoiceLevels, VoiceLink, VoiceMode, WakeSource,
};
use support::{
    DrivenEngine, FakeCards, FakeProfiles, FixedClock, Setup, ask, done, setup,
    setup_engine_with_cards, spoken_turn, until, until_ended, wake,
};
use tokio::sync::{Notify, mpsc, watch};
use tokio_util::sync::CancellationToken;

async fn send(orchestrator: &Orchestrator, command: Command) -> CommandOutcome {
    orchestrator.try_handle(command).await.unwrap()
}

/// Emits `tts.started` for `turn_id` and waits until the core recorded it.
async fn start_speaking(s: &mut Setup, turn_id: &TurnId) {
    s.voice.emit(VoiceEvent::TtsStarted {
        turn_id: turn_id.clone(),
    });
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::SpeechState { speaking: true })
    })
    .await;
}

#[tokio::test]
async fn waking_while_speaking_silences_the_voice_and_interrupts_the_turn() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Le mail parle de"]))],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnDelta { .. })
    })
    .await;
    start_speaking(&mut s, &turn_id).await;

    assert_eq!(
        send(&s.orchestrator, Command::ListenWake).await,
        CommandOutcome::Accepted
    );
    let seen = until(&mut s.events, |envelope| {
        matches!(
            envelope.event,
            Event::ListenWoke {
                source: WakeSource::Shortcut
            }
        )
    })
    .await;
    assert!(s.voice.stops() >= 1);
    assert!(seen.iter().any(|envelope| {
        envelope.turn_id.as_ref() == Some(&turn_id)
            && matches!(
                envelope.event,
                Event::TurnEnded {
                    status: TurnStatus::Interrupted,
                    ..
                }
            )
    }));
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
}

#[tokio::test]
async fn waking_while_thinking_without_speaking_leaves_the_turn_running() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Le mail"]))],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    let turn_id = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnDelta { .. })
    })
    .await;

    assert_eq!(
        send(&s.orchestrator, Command::ListenWake).await,
        CommandOutcome::Accepted
    );
    assert_eq!(s.voice.stops(), 0);
    assert_eq!(s.orchestrator.listen_state(), ListenState::Active);
    assert_eq!(
        s.orchestrator.session().turns[0].status,
        TurnStatus::Running
    );

    s.orchestrator.interrupt(&turn_id).await.unwrap();
    until_ended(&mut s.events, &turn_id).await;
}

#[tokio::test]
async fn waking_while_a_card_waits_silences_the_voice_and_keeps_the_turn() {
    let engine = Arc::new(DrivenEngine::default());
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let sessions = Arc::new(SessionManager::new(Arc::new(MockSessionStore::new())));
    let cards = Arc::new(FakeCards::default());
    let orchestrator = setup_engine_with_cards(
        engine.clone(),
        voice.clone(),
        bus,
        true,
        sessions,
        cards.clone(),
    );
    let _listener = orchestrator.listen().unwrap();

    let turn_id = orchestrator.submit(ask("supprime a.txt")).await.unwrap();
    let card = PermissionRequest::new(ToolPlan {
        id: PlanId::new("plan-1"),
        calls: Vec::new(),
        announcement: "Je vais supprimer a.txt, je le fais ?".into(),
        untrusted_sources: Vec::new(),
    });
    cards.pending.lock().push(card);
    voice.emit(VoiceEvent::TtsStarted {
        turn_id: turn_id.clone(),
    });
    until(&mut events, |envelope| {
        matches!(envelope.event, Event::SpeechState { speaking: true })
    })
    .await;

    assert_eq!(
        send(&orchestrator, Command::ListenWake).await,
        CommandOutcome::Accepted
    );
    assert_eq!(voice.stops(), 1);
    assert_eq!(orchestrator.listen_state(), ListenState::Active);
    assert_eq!(orchestrator.session().turns[0].status, TurnStatus::Running);
    assert_eq!(cards.pending.lock().len(), 1);

    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &turn_id).await;
}

#[tokio::test]
async fn a_late_tts_ended_after_waking_leaves_a_long_request_heard() {
    let mut s = setup(
        vec![
            Answer::Hang(text(&["Première réponse."])),
            says(&["C'est noté."]),
        ],
        FakeTools::new(&[]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();
    wake(&s.orchestrator, &mut s.events).await;
    let first = s.orchestrator.submit(ask("raconte")).await.unwrap();
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::TurnDelta { .. })
    })
    .await;
    start_speaking(&mut s, &first).await;

    assert_eq!(
        send(&s.orchestrator, Command::ListenWake).await,
        CommandOutcome::Accepted
    );
    until_ended(&mut s.events, &first).await;
    while s.events.try_recv().is_ok() {}

    // Late end of the silenced speech: must not switch the window to `Answer`.
    s.voice.emit(VoiceEvent::TtsEnded { turn_id: first });
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::SpeechState { speaking: false })
    })
    .await;

    // Past 200 characters (`FLOW_CHARS`), ignored in an answer window.
    spoken_turn(&mut s, &"le lait et le pain, ".repeat(15), Lang::Fr).await;
    assert_eq!(s.orchestrator.session().turns.len(), 2);
}

#[tokio::test]
async fn waking_with_a_closed_microphone_cuts_nothing() {
    for mode in [VoiceMode::Muted, VoiceMode::Ptt] {
        let mut s = setup(
            vec![Answer::Hang(text(&["Le mail parle de"]))],
            FakeTools::new(&[]),
            true,
        );
        let _listener = s.orchestrator.listen().unwrap();
        let turn_id = s.orchestrator.submit(ask("résume le mail")).await.unwrap();
        until(&mut s.events, |envelope| {
            matches!(envelope.event, Event::TurnDelta { .. })
        })
        .await;
        start_speaking(&mut s, &turn_id).await;

        match mode {
            VoiceMode::Muted => {
                assert_eq!(
                    send(&s.orchestrator, Command::VoiceMute { muted: true }).await,
                    CommandOutcome::Accepted
                );
            }
            VoiceMode::Ptt => {
                let settings = Box::new(CoreSettings {
                    push_to_talk: true,
                    ..s.orchestrator.settings()
                });
                assert_eq!(
                    send(&s.orchestrator, Command::SettingsUpdate { settings }).await,
                    CommandOutcome::Accepted
                );
            }
            VoiceMode::Listen => unreachable!(),
        }
        let stops = s.voice.stops();

        assert_eq!(
            send(&s.orchestrator, Command::ListenWake).await,
            CommandOutcome::Rejected {
                error: CommandError::MicrophoneClosed { mode }
            }
        );
        assert_eq!(s.voice.stops(), stops, "{mode:?}");
        assert_eq!(
            s.orchestrator.session().turns[0].status,
            TurnStatus::Running,
            "{mode:?}"
        );
        assert_eq!(s.orchestrator.listen_state(), ListenState::Idle, "{mode:?}");

        s.orchestrator.interrupt(&turn_id).await.unwrap();
        until_ended(&mut s.events, &turn_id).await;
    }
}

/// Holds the first `stop` and signals when `set_mode(Ptt)` runs.
#[derive(Default)]
struct GatedVoice {
    inner: MockVoiceLink,
    hold_stop: AtomicBool,
    stop_hit: Notify,
    stop_go: Notify,
    mode_hit: Notify,
}

#[async_trait]
impl VoiceLink for GatedVoice {
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        self.inner.speak(text, turn_id, lang).await
    }
    async fn end_turn(&self, turn_id: TurnId) {
        self.inner.end_turn(turn_id).await;
    }
    async fn stop(&self) {
        if self.hold_stop.swap(false, Ordering::AcqRel) {
            self.stop_hit.notify_one();
            self.stop_go.notified().await;
        }
        self.inner.stop().await;
    }
    async fn stop_turn(&self, turn_id: TurnId) {
        if self.hold_stop.swap(false, Ordering::AcqRel) {
            self.stop_hit.notify_one();
            self.stop_go.notified().await;
        }
        self.inner.stop_turn(turn_id).await;
    }
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        let result = self.inner.set_mode(mode).await;
        if mode == VoiceMode::Ptt {
            self.mode_hit.notify_one();
        }
        result
    }
    async fn set_listen_state(&self, state: ListenState) {
        self.inner.set_listen_state(state).await;
    }
    async fn push_to_talk(&self, pressed: bool, press: u32) {
        self.inner.push_to_talk(pressed, press).await;
    }
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        self.inner.configure(settings).await
    }
    async fn input_devices(&self) -> Vec<AudioDevice> {
        self.inner.input_devices().await
    }
    async fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceError> {
        self.inner.voices().await
    }
    async fn report_levels(&self, enabled: bool) {
        self.inner.report_levels(enabled).await;
    }
    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.inner.levels()
    }
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.inner.take_events()
    }
}

/// A tool that waits for the test before returning, so the next call in the
/// plan (`settings.set`) starts once the wake cut is under way.
#[derive(Default)]
struct GatedTool {
    hit: Notify,
    go: Notify,
}

#[async_trait]
impl ToolExecutor for GatedTool {
    async fn tools(&self) -> Vec<RegisteredTool> {
        vec![RegisteredTool {
            plugin_id: PluginId::new("jarvis.test"),
            spec: ToolSpec {
                name: "gate.go".to_owned(),
                description: "Waits for the test.".to_owned(),
                input_schema: serde_json::json!({ "type": "object" }),
            },
        }]
    }
    async fn call(
        &self,
        _turn_id: &TurnId,
        _lang: Lang,
        call: &ToolCall,
        _cancel: CancellationToken,
    ) -> ToolResult {
        self.hit.notify_one();
        self.go.notified().await;
        ToolResult {
            call_id: call.id.clone(),
            content: vec![ToolContent::Text {
                text: "ok".to_owned(),
            }],
            outcome: ToolOutcome::Done,
            undo: None,
            receipt: None,
            awaits: None,
            recorded: None,
            names: None,
        }
    }
    async fn register(&self, _plugin: &PluginEngineSpec) -> Result<(), EngineError> {
        Ok(())
    }
    async fn unregister(&self, _plugin_id: &PluginId) {}
    fn take_notices(&self) -> Option<mpsc::Receiver<(PluginId, PluginNoticeMessage)>> {
        None
    }
}

#[tokio::test]
async fn changing_push_to_talk_during_a_wake_cut_never_deadlocks() {
    let voice = Arc::new(GatedVoice::default());
    let tool = Arc::new(GatedTool::default());
    let model = fakes::model(vec![
        calls(&[
            ("gate.go", "{}"),
            ("settings.set", r#"{"key":"pushToTalk","value":true}"#),
        ]),
        says(&["C'est fait."]),
    ]);
    let link = SettingsLink::default();
    let memory = Arc::new(Memory::new(Arc::new(MockMemoryStore::new())));
    let engine = AgentLoop::new(model, tool.clone(), FakeGate::allowing())
        .with_memory(Arc::clone(&memory))
        .with_settings_tools(link.clone());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let orchestrator = Arc::new(Orchestrator::new(
        OrchestratorPorts {
            engine: Arc::new(engine),
            judge: Arc::new(jarvis_protocol::mock::MockSpeechJudge::new(Vec::new())),
            voice: voice.clone(),
            profiles: Arc::new(FakeProfiles::new()),
            cards: Arc::new(FakeCards::default()),
            settings: Arc::new(MockSettingsStore::new(true)),
            sessions: Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
            memory,
            clock: Arc::new(FixedClock),
        },
        bus,
        support::config(true),
    ));
    orchestrator.answer_settings_tools(&link);
    let _listener = orchestrator.listen().unwrap();

    let turn_id = orchestrator
        .submit(ask("active appuyer pour parler"))
        .await
        .unwrap();
    tool.hit.notified().await;
    voice.inner.emit(VoiceEvent::TtsStarted { turn_id });
    until(&mut events, |envelope| {
        matches!(envelope.event, Event::SpeechState { speaking: true })
    })
    .await;

    voice.hold_stop.store(true, Ordering::Release);
    let (outcome, ()) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(send(&orchestrator, Command::ListenWake), async {
            voice.stop_hit.notified().await;
            tool.go.notify_one();
            voice.mode_hit.notified().await;
            voice.stop_go.notify_one();
        })
    })
    .await
    .expect("deadlock between wake cut and pushToTalk");

    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::MicrophoneClosed {
                mode: VoiceMode::Ptt
            }
        }
    );
    assert_eq!(orchestrator.voice_mode(), VoiceMode::Ptt);
    assert_eq!(orchestrator.listen_state(), ListenState::Idle);
}
