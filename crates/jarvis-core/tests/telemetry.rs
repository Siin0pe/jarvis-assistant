//! The HUD's telemetry and sound levels (JAR-140, spec §6.7, ENF-02): a
//! tick every second and the levels only while the HUD is visible, each
//! value read where it is measured, on tokio's paused clock.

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

use async_trait::async_trait;
use jarvis_core::{EventBus, Orchestrator, SessionManager, TELEMETRY_TICK, Telemetry};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    AudioDevice, Command, CommandOutcome, CoreSettings, EngineEvent, Event, EventEnvelope,
    GpuProbe, GpuSample, Lang, ListenState, ModelProfileId, TokenUsage, TurnId, TurnStatus,
    VoiceError, VoiceEvent, VoiceLevels, VoiceLink, VoiceMode,
};
use support::{DrivenEngine, FakeCards, ManualClock, ask, eventually, until_ended};
use tokio::sync::{broadcast, mpsc, watch};

/// A card that reads the same values every time.
struct FixedGpu;

#[async_trait]
impl GpuProbe for FixedGpu {
    async fn sample(&self) -> GpuSample {
        GpuSample {
            vram_used_mib: Some(5_120),
            vram_total_mib: Some(8_188),
            gpu_percent: Some(37.5),
        }
    }
}

/// A machine whose card nobody reads: every value unknown.
struct NoGpu;

#[async_trait]
impl GpuProbe for NoGpu {
    async fn sample(&self) -> GpuSample {
        GpuSample::default()
    }
}

/// The mock voice, whose `report_levels` holds the call 100 ms once it has
/// told the voice: a caller can be dropped while it waits there.
struct HeldVoice(Arc<MockVoiceLink>);

#[async_trait]
impl VoiceLink for HeldVoice {
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        self.0.speak(text, turn_id, lang).await
    }
    async fn end_turn(&self, turn_id: TurnId) {
        self.0.end_turn(turn_id).await;
    }
    async fn stop(&self) {
        self.0.stop().await;
    }
    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        self.0.set_mode(mode).await
    }
    async fn set_listen_state(&self, state: ListenState) {
        self.0.set_listen_state(state).await;
    }
    async fn push_to_talk(&self, pressed: bool) {
        self.0.push_to_talk(pressed).await;
    }
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        self.0.configure(settings).await
    }
    async fn input_devices(&self) -> Vec<AudioDevice> {
        self.0.input_devices().await
    }
    async fn voices(&self) -> Result<Vec<jarvis_protocol::VoiceInfo>, VoiceError> {
        self.0.voices().await
    }
    async fn report_levels(&self, enabled: bool) {
        self.0.report_levels(enabled).await;
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.0.levels()
    }
    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.0.take_events()
    }
}

struct Feed {
    bus: EventBus,
    telemetry: Telemetry,
    orchestrator: Arc<Orchestrator>,
    engine: Arc<DrivenEngine>,
    voice: Arc<MockVoiceLink>,
    clock: Arc<ManualClock>,
    events: broadcast::Receiver<EventEnvelope>,
}

fn feed(gpu: Arc<dyn GpuProbe>) -> Feed {
    let engine = Arc::new(DrivenEngine::default());
    let voice = Arc::new(MockVoiceLink::default());
    let clock = Arc::new(ManualClock::new());
    let bus = EventBus::new();
    let events = bus.subscribe();
    let orchestrator = support::setup_engine_clocked(
        engine.clone(),
        voice.clone(),
        bus.clone(),
        true,
        Arc::new(SessionManager::new(Arc::new(MockSessionStore::new()))),
        Arc::new(FakeCards::default()),
        clock.clone(),
    );
    let telemetry = Telemetry::new(bus.clone(), Arc::clone(&orchestrator), voice.clone(), gpu);
    Feed {
        bus,
        telemetry,
        orchestrator,
        engine,
        voice,
        clock,
        events,
    }
}

/// The events published so far, without waiting.
fn published(events: &mut broadcast::Receiver<EventEnvelope>) -> Vec<Event> {
    let mut seen = Vec::new();
    while let Ok(envelope) = events.try_recv() {
        seen.push(envelope.event);
    }
    seen
}

fn ticks(events: &[Event]) -> Vec<&Event> {
    events
        .iter()
        .filter(|event| matches!(event, Event::TelemetryTick { .. }))
        .collect()
}

fn levels(events: &[Event]) -> Vec<(u8, u8)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::VoiceLevel { input, output } => Some((*input, *output)),
            _ => None,
        })
        .collect()
}

/// Lets the feed's tasks run up to `elapsed` from now, on the paused clock.
async fn run_for(elapsed: Duration) {
    tokio::time::sleep(elapsed).await;
    tokio::task::yield_now().await;
}

/// Ends a turn whose model counted `prompt` tokens, answered 20, at
/// `speed`.
async fn answered(f: &mut Feed, prompt: u32, speed: Option<f32>) {
    let turn = f.orchestrator.submit(ask("et demain ?")).await;
    f.engine.send(EngineEvent::Done {
        status: TurnStatus::Done,
        error: None,
        usage: Some(TokenUsage {
            prompt_tokens: prompt,
            completion_tokens: 20,
            tokens_per_second: speed,
        }),
    });
    until_ended(&mut f.events, &turn).await;
}

fn shown() -> Command {
    Command::HudVisibility { visible: true }
}

fn hidden() -> Command {
    Command::HudVisibility { visible: false }
}

#[tokio::test(start_paused = true)]
async fn a_visible_hud_gets_a_tick_every_second() {
    let mut f = feed(Arc::new(FixedGpu));
    assert_eq!(
        f.telemetry.try_handle(shown()).await,
        Ok(CommandOutcome::Accepted)
    );
    // At once, then at 1, 2 and 3 s; the next is due at 4 s.
    run_for(Duration::from_millis(3_500)).await;
    let seen = published(&mut f.events);
    assert_eq!(ticks(&seen).len(), 4, "{seen:?}");
    run_for(TELEMETRY_TICK).await;
    assert_eq!(ticks(&published(&mut f.events)).len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_hidden_hud_gets_no_tick() {
    let mut f = feed(Arc::new(FixedGpu));
    run_for(Duration::from_secs(5)).await;
    assert_eq!(
        published(&mut f.events),
        Vec::new(),
        "hidden from the start"
    );

    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(1_500)).await;
    assert_eq!(ticks(&published(&mut f.events)).len(), 2);

    f.telemetry.try_handle(hidden()).await.unwrap();
    run_for(Duration::from_secs(10)).await;
    assert_eq!(published(&mut f.events), Vec::new(), "nothing once hidden");
}

#[tokio::test(start_paused = true)]
async fn shown_twice_the_hud_still_gets_one_tick_a_second() {
    let mut f = feed(Arc::new(FixedGpu));
    f.telemetry.try_handle(shown()).await.unwrap();
    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(2_500)).await;
    assert_eq!(ticks(&published(&mut f.events)).len(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_tick_reads_each_value_where_it_is_measured() {
    let mut f = feed(Arc::new(FixedGpu));
    let _listener = f.orchestrator.listen().unwrap();
    let turn = f.orchestrator.submit(ask("quelle heure est-il ?")).await;
    f.engine
        .send(EngineEvent::TextDelta("Il est neuf heures.".into()));
    // The voice speaks 700 ms after the request (ENF-01).
    f.clock.advance(700);
    f.voice.emit(VoiceEvent::TtsStarted {
        turn_id: turn.clone(),
    });
    eventually(|| f.orchestrator.measures().first_word_ms.is_some()).await;
    f.engine.send(EngineEvent::Done {
        status: TurnStatus::Done,
        error: None,
        usage: Some(TokenUsage {
            prompt_tokens: 1_200,
            completion_tokens: 34,
            tokens_per_second: Some(18.5),
        }),
    });
    until_ended(&mut f.events, &turn).await;

    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(10)).await;
    let seen = published(&mut f.events);
    assert_eq!(
        ticks(&seen),
        [&Event::TelemetryTick {
            vram_used_mib: Some(5_120),
            vram_total_mib: Some(8_188),
            gpu_percent: Some(37.5),
            tokens_per_second: Some(18.5),
            last_first_word_ms: Some(700),
            context_used_tokens: 1_234,
            context_max_tokens: 32_768,
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn an_unknown_value_stays_unknown() {
    let mut f = feed(Arc::new(NoGpu));
    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(10)).await;
    assert_eq!(
        ticks(&published(&mut f.events)),
        [&Event::TelemetryTick {
            vram_used_mib: None,
            vram_total_mib: None,
            gpu_percent: None,
            tokens_per_second: None,
            last_first_word_ms: None,
            context_used_tokens: 0,
            context_max_tokens: 32_768,
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn an_answer_the_model_did_not_time_keeps_the_last_speed() {
    let mut f = feed(Arc::new(NoGpu));
    answered(&mut f, 900, Some(21.0)).await;
    answered(&mut f, 1_500, None).await;
    let measures = f.orchestrator.measures();
    assert_eq!(measures.tokens_per_second, Some(21.0));
    assert_eq!(measures.context_used_tokens, 1_520);

    // A new conversation holds nothing in the model's context yet.
    f.orchestrator.close_session().await;
    assert_eq!(f.orchestrator.measures().context_used_tokens, 0);
    assert_eq!(f.orchestrator.measures().tokens_per_second, Some(21.0));
}

#[tokio::test(start_paused = true)]
async fn the_levels_follow_the_hud_and_stop_with_it() {
    let mut f = feed(Arc::new(NoGpu));
    f.voice.set_levels(VoiceLevels {
        input: 10,
        output: 0,
    });
    assert!(!f.voice.levels_reported(), "not measured while hidden");

    f.telemetry.try_handle(shown()).await.unwrap();
    assert!(f.voice.levels_reported());
    run_for(Duration::from_millis(10)).await;
    assert_eq!(
        levels(&published(&mut f.events)),
        [],
        "a level from before the HUD was shown is stale"
    );
    f.voice.set_levels(VoiceLevels {
        input: 42,
        output: 7,
    });
    run_for(Duration::from_millis(10)).await;
    assert_eq!(levels(&published(&mut f.events)), [(42, 7)]);

    f.telemetry.try_handle(hidden()).await.unwrap();
    assert!(!f.voice.levels_reported());
    f.voice.set_levels(VoiceLevels {
        input: 80,
        output: 60,
    });
    run_for(Duration::from_secs(2)).await;
    assert_eq!(published(&mut f.events), Vec::new());
}

#[tokio::test(start_paused = true)]
async fn levels_faster_than_the_relay_keep_only_the_latest() {
    let mut f = feed(Arc::new(NoGpu));
    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(10)).await;
    drop(published(&mut f.events));
    // Three values before the relay runs: only the last is relayed.
    for input in [10, 20, 30] {
        f.voice.set_levels(VoiceLevels { input, output: 0 });
    }
    run_for(Duration::from_millis(10)).await;
    assert_eq!(levels(&published(&mut f.events)), [(30, 0)]);
}

#[tokio::test(start_paused = true)]
async fn the_context_is_counted_in_the_profile_that_holds_it() {
    let mut f = feed(Arc::new(NoGpu));
    answered(&mut f, 2_000, Some(12.0)).await;
    assert_eq!(f.orchestrator.measures().context_used_tokens, 2_020);

    let light = ModelProfileId::new("light");
    f.orchestrator
        .try_handle(Command::ProfileSelect { profile: light })
        .await
        .unwrap();
    // The light model holds nothing of the conversation yet.
    assert_eq!(f.orchestrator.measures().context_used_tokens, 0);
    assert_eq!(f.orchestrator.measures().tokens_per_second, Some(12.0));
    answered(&mut f, 500, Some(12.0)).await;
    assert_eq!(f.orchestrator.measures().context_used_tokens, 520);
}

#[tokio::test(start_paused = true)]
async fn a_show_dropped_while_the_voice_is_told_is_set_right_by_the_hide() {
    let mut f = feed(Arc::new(NoGpu));
    let telemetry = Telemetry::new(
        f.bus.clone(),
        Arc::clone(&f.orchestrator),
        Arc::new(HeldVoice(f.voice.clone())),
        Arc::new(NoGpu),
    );
    let shown = tokio::time::timeout(Duration::from_millis(10), telemetry.set_visible(true)).await;
    assert!(shown.is_err(), "dropped while the voice holds the call");
    assert!(f.voice.levels_reported());

    telemetry.set_visible(false).await;
    assert!(!f.voice.levels_reported(), "the voice stops measuring");
    drop(published(&mut f.events));
    run_for(Duration::from_secs(3)).await;
    assert_eq!(published(&mut f.events), Vec::new(), "no tick once hidden");
}

#[tokio::test(start_paused = true)]
async fn a_dropped_telemetry_stops_its_ticks() {
    let mut f = feed(Arc::new(NoGpu));
    f.telemetry.set_visible(true).await;
    run_for(Duration::from_millis(10)).await;
    drop(f.telemetry);
    drop(published(&mut f.events));
    run_for(Duration::from_secs(3)).await;
    assert_eq!(published(&mut f.events), Vec::new());
}

#[tokio::test]
async fn another_command_is_given_back() {
    let f = feed(Arc::new(NoGpu));
    assert_eq!(
        f.telemetry.try_handle(Command::Status).await,
        Err(Command::Status)
    );
}
