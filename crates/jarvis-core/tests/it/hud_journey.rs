//! What the HUD receives for a spoken exchange, from the core itself: the
//! wake word, a request that calls a tool, its answer spoken,
//! then a pause from the HUD. The events are the ones the orchestrator
//! publishes on the fake voice, in the order it publishes them; the HUD's
//! test replays them through its store and checks the orb and the central
//! core go through every state (`src/lib/stores/journey.test.ts`).
//!
//! With `TS_RS_EXPORT_DIR` set (`.cargo/config.toml`), the stream is written
//! as the fixture `core_journey.json`, its numbers and times made
//! reproducible: the HUD's fixtures come from Rust, never written by hand.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use fakes::{FakeTools, calls, returns, says};
use jarvis_protocol::{
    Command, Event, EventEnvelope, Lang, LatencyStats, ListenState, TurnId, VoiceEvent, WakeSource,
};
use support::{next, said, setup, until, until_ended, woke};

/// Time between two events of the fixture, in milliseconds: the demo
/// replays it at a pace a person can follow.
const FIXTURE_STEP_MS: u64 = 600;

/// The short name of each event, in the order the core published them.
fn names(events: &[EventEnvelope]) -> Vec<&'static str> {
    events
        .iter()
        .map(|envelope| match envelope.event {
            Event::ListenState {
                state: ListenState::Active,
            } => "active",
            Event::ListenState {
                state: ListenState::Paused,
            } => "paused",
            Event::ListenWoke { .. } => "woke",
            Event::TurnStarted { .. } => "started",
            Event::TurnWorking => "working",
            Event::ToolCall { .. } => "call",
            Event::ToolResult { .. } => "result",
            Event::TurnDelta { .. } => "delta",
            Event::TurnEnded { .. } => "ended",
            Event::SpeechState { speaking: true } => "speaking",
            Event::SpeechState { speaking: false } => "silent",
            _ => "other",
        })
        .collect()
}

/// `events` as reproducible JSON, for the fixture: numbered from 1, a step
/// of [`FIXTURE_STEP_MS`] apart, and the turn's id, which the tool calls'
/// ids are built from (`agent/calls.rs`), replaced by `turn-1` wherever it
/// appears. The latency measures and the tool's run are timed on the
/// machine's clock: the fixture gives the turn a first token at 400 ms and
/// an end at 1,800 ms, and the tool a run of 1,200 ms, instead.
fn reproducible(events: &[EventEnvelope], turn_id: &TurnId) -> String {
    let events: Vec<EventEnvelope> = events
        .iter()
        .zip(1..)
        .map(|(envelope, seq)| EventEnvelope {
            seq,
            ts_ms: jarvis_protocol::Millis::new(seq * FIXTURE_STEP_MS),
            turn_id: envelope.turn_id.clone(),
            event: match &envelope.event {
                Event::TurnEnded { status, error, .. } => Event::TurnEnded {
                    status: *status,
                    latency: LatencyStats {
                        first_token_ms: Some(jarvis_protocol::Millis::new(400)),
                        first_word_ms: None,
                        total_ms: jarvis_protocol::Millis::new(1_800),
                    },
                    error: error.clone(),
                },
                Event::ToolResult { result, .. } => Event::ToolResult {
                    result: result.clone(),
                    duration_ms: Some(jarvis_protocol::Millis::new(1_200)),
                },
                event => event.clone(),
            },
        })
        .collect();
    serde_json::to_string_pretty(&events)
        .unwrap()
        .replace(turn_id.as_str(), "turn-1")
}

#[tokio::test]
async fn a_spoken_exchange_publishes_every_state_the_hud_draws() {
    let mut s = setup(
        vec![calls(&[("files.search", "{}")]), says(&["Il est 9 h 30."])],
        FakeTools::new(&[("jarvis.files", "files.search", returns("9 h 30"))]),
        true,
    );
    let _listener = s.orchestrator.listen().unwrap();

    // « Jarvis »: the state, then the wake itself.
    s.voice.emit(VoiceEvent::Wake);
    let mut seen = woke(&mut s.events, WakeSource::WakeWord).await;

    // The request, a tool, the answer; then its sound, as the speaker
    // reports it once the model was done (a fast model ends the turn first).
    s.voice.emit(said("Quelle heure est-il ?", Lang::Fr));
    let started = next(&mut s.events).await;
    let turn_id = started.turn_id.clone().unwrap();
    seen.push(started);
    seen.extend(until_ended(&mut s.events, &turn_id).await);
    for event in [
        VoiceEvent::TtsStarted {
            turn_id: turn_id.clone(),
        },
        VoiceEvent::TtsEnded {
            turn_id: turn_id.clone(),
        },
    ] {
        s.voice.emit(event);
        seen.extend(
            until(&mut s.events, |envelope| {
                matches!(envelope.event, Event::SpeechState { .. })
            })
            .await,
        );
    }

    // A pause from the HUD in the follow-up window.
    s.orchestrator
        .try_handle(Command::ListenPause)
        .await
        .unwrap();
    seen.extend(
        until(&mut s.events, |envelope| {
            envelope.event
                == Event::ListenState {
                    state: ListenState::Paused,
                }
        })
        .await,
    );

    let names: Vec<&str> = names(&seen)
        .into_iter()
        .filter(|name| *name != "other")
        .collect();
    assert_eq!(
        names,
        [
            "active", "woke", "started", "working", "call", "result", "delta", "ended", "speaking",
            "silent", "paused"
        ]
    );
    assert!(seen.iter().any(|envelope| envelope.event
        == Event::ListenWoke {
            source: WakeSource::WakeWord
        }));

    if let Some(dir) = std::env::var_os("TS_RS_EXPORT_DIR") {
        let dir = std::path::Path::new(&dir).join("fixtures");
        std::fs::create_dir_all(&dir).unwrap();
        let json = reproducible(&seen, &turn_id);
        std::fs::write(dir.join("core_journey.json"), json + "\n").unwrap();
    }
}
