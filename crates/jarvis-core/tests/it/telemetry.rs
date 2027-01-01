//! The HUD's telemetry and sound levels (spec §6.7, ENF-02): a
//! tick every second and the levels only while the HUD is visible, each
//! value read where it is measured, on tokio's paused clock.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::orchestrator as support;
use crate::support::probes;

use std::sync::Arc;
use std::time::Duration;

use jarvis_core::{EventBus, Orchestrator, SessionManager, TELEMETRY_TICK, Telemetry};
use jarvis_protocol::mock::{MockSessionStore, MockVoiceLink};
use jarvis_protocol::{
    Command, CommandOutcome, EngineEvent, Event, EventEnvelope, GpuProbe, ModelProfileId,
    TokenUsage, TurnStatus, VoiceEvent, VoiceLevels,
};
use probes::{CountingCpu, FixedGpu, HeldVoice, Network, NoCpu, NoGpu};
use support::{DrivenEngine, FakeCards, ManualClock, ask, eventually, until, until_ended};
use tokio::sync::broadcast;

struct Feed {
    bus: EventBus,
    telemetry: Telemetry,
    orchestrator: Arc<Orchestrator>,
    engine: Arc<DrivenEngine>,
    voice: Arc<MockVoiceLink>,
    clock: Arc<ManualClock>,
    network: Arc<Network>,
    events: broadcast::Receiver<EventEnvelope>,
}

/// The CPU loads of the ticks published.
fn loads(events: &[Event]) -> Vec<Option<f32>> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::TelemetryTick { cpu_percent, .. } => Some(*cpu_percent),
            _ => None,
        })
        .collect()
}

fn feed(gpu: Arc<dyn GpuProbe>) -> Feed {
    let engine = Arc::new(DrivenEngine::default());
    let voice = Arc::new(MockVoiceLink::default());
    let clock = Arc::new(ManualClock::new());
    let bus = EventBus::new();
    let network = Arc::new(Network::default());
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
    let telemetry = Telemetry::new(
        bus.clone(),
        Arc::clone(&orchestrator),
        voice.clone(),
        gpu,
        Arc::new(CountingCpu::default()),
        network.clone(),
    );
    Feed {
        bus,
        telemetry,
        orchestrator,
        engine,
        voice,
        clock,
        network,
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
    let turn = f.orchestrator.submit(ask("et demain ?")).await.unwrap();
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
    let turn = f
        .orchestrator
        .submit(ask("quelle heure est-il ?"))
        .await
        .unwrap();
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
    // Waits for the tick itself, never a fixed delay: if the feed's first
    // tick is scheduled later, the test waits for the effect instead of
    // failing on a delay.
    let seen: Vec<Event> = until(&mut f.events, |envelope| {
        matches!(envelope.event, Event::TelemetryTick { .. })
    })
    .await
    .into_iter()
    .map(|envelope| envelope.event)
    .collect();
    // Read on the real clock (`Instant`): its value is checked by
    // `the_first_token_is_known_while_the_answer_is_written`.
    let first_token = f.orchestrator.measures().first_token_ms;
    assert!(first_token.is_some());
    assert_eq!(
        ticks(&seen),
        [&Event::TelemetryTick {
            vram_used_mib: Some(jarvis_protocol::Mib::new(5_120)),
            vram_total_mib: Some(jarvis_protocol::Mib::new(8_188)),
            gpu_percent: Some(37.5),
            gpu_name: Some("NVIDIA GeForce RTX 4060".to_owned()),
            cpu_percent: None,
            online: Some(true),
            tokens_per_second: Some(18.5),
            last_first_token_ms: first_token,
            last_first_word_ms: Some(jarvis_protocol::Millis::new(700)),
            context_used_tokens: 1_234,
            context_max_tokens: 32_768,
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn the_first_load_after_each_show_is_dropped() {
    let mut f = feed(Arc::new(NoGpu));
    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(2_500)).await;
    // The first reading (10) covers the time before the HUD was shown.
    assert_eq!(
        loads(&published(&mut f.events)),
        [None, Some(11.0), Some(12.0)]
    );

    f.telemetry.try_handle(hidden()).await.unwrap();
    run_for(Duration::from_secs(60)).await;
    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(1_500)).await;
    // Hidden, nothing was read (ENF-02); shown again, 13 is dropped too.
    assert_eq!(loads(&published(&mut f.events)), [None, Some(14.0)]);
}

#[tokio::test(start_paused = true)]
async fn each_tick_says_whether_the_network_is_there() {
    let mut f = feed(Arc::new(NoGpu));
    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(10)).await;
    *f.network.0.lock() = Some(false);
    run_for(TELEMETRY_TICK).await;
    *f.network.0.lock() = Some(true);
    run_for(TELEMETRY_TICK).await;
    let seen: Vec<Option<bool>> = published(&mut f.events)
        .iter()
        .filter_map(|event| match event {
            Event::TelemetryTick { online, .. } => Some(*online),
            _ => None,
        })
        .collect();
    assert_eq!(seen, [Some(true), Some(false), Some(true)]);
}

#[tokio::test(start_paused = true)]
async fn the_speed_follows_the_answer_being_written() {
    let mut f = feed(Arc::new(NoGpu));
    answered(&mut f, 900, Some(21.0)).await;
    let turn = f
        .orchestrator
        .submit(ask("et après-demain ?"))
        .await
        .unwrap();
    f.engine.send(EngineEvent::Speed(33.5));
    eventually(|| f.orchestrator.measures().tokens_per_second == Some(33.5)).await;
    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(10)).await;
    let seen = published(&mut f.events);
    assert!(
        matches!(
            ticks(&seen)[..],
            [Event::TelemetryTick {
                tokens_per_second: Some(33.5),
                ..
            }]
        ),
        "{seen:?}"
    );
    // At rest, the answer's own speed.
    f.engine.send(EngineEvent::Done {
        status: TurnStatus::Done,
        error: None,
        usage: Some(TokenUsage {
            prompt_tokens: 950,
            completion_tokens: 20,
            tokens_per_second: Some(30.0),
        }),
    });
    until_ended(&mut f.events, &turn).await;
    assert_eq!(f.orchestrator.measures().tokens_per_second, Some(30.0));
}

#[tokio::test(start_paused = true)]
async fn the_first_token_is_known_while_the_answer_is_written() {
    let f = feed(Arc::new(NoGpu));
    f.orchestrator.submit(ask("et demain ?")).await.unwrap();
    // `first_token_ms` runs on `Instant`, which no paused clock moves.
    std::thread::sleep(Duration::from_millis(30));
    f.engine.send(EngineEvent::TextDelta("Demain".into()));
    eventually(|| f.orchestrator.measures().first_token_ms.is_some()).await;
    let first = f.orchestrator.measures().first_token_ms.unwrap();
    assert!((30..10_000).contains(&first.get()), "{first}");
    // Later text does not move it.
    std::thread::sleep(Duration::from_millis(30));
    f.engine.send(EngineEvent::TextDelta(" aussi.".into()));
    f.engine.send(EngineEvent::Speed(12.0));
    eventually(|| f.orchestrator.measures().tokens_per_second.is_some()).await;
    assert_eq!(f.orchestrator.measures().first_token_ms, Some(first));
}

#[tokio::test(start_paused = true)]
async fn an_unknown_value_stays_unknown() {
    let mut f = feed(Arc::new(NoGpu));
    *f.network.0.lock() = None;
    f.telemetry.try_handle(shown()).await.unwrap();
    run_for(Duration::from_millis(10)).await;
    assert_eq!(
        ticks(&published(&mut f.events)),
        [&Event::TelemetryTick {
            vram_used_mib: None,
            vram_total_mib: None,
            gpu_percent: None,
            gpu_name: None,
            cpu_percent: None,
            online: None,
            tokens_per_second: None,
            last_first_token_ms: None,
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
        Arc::new(NoCpu),
        Arc::new(Network::default()),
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
