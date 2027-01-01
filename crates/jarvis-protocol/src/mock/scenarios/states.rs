//! One scripted stream per state the HUD draws: at rest, paused,
//! listening, thinking, speaking, a turn with tools, telemetry. Each starts
//! from what the core sends a HUD that has just connected, so a replay of
//! one stream alone reaches the state it is named after.

use serde_json::{Value, json};

use crate::event::{Event, EventEnvelope};
use crate::home::{HomeEntry, HomeOpen};
use crate::ids::{PlanId, PluginId, ToolCallId};
use crate::model::ModelHealth;
use crate::permission::{AlwaysOffer, Decision, PlannedCall, ToolPlan};
use crate::plugin::{ToolAsk, ToolEffect};
use crate::tool::{Localized, ToolCall, ToolOutcome};
use crate::turn::{LatencyStats, TurnStatus, UserInput};
use crate::units::Timestamp;
use crate::voice::{Lang, ListenState, VoiceHealth};

use super::script::{Script, tool_call, tool_result};

/// Time between two `voice.level` events: the core relays at most 30 a
/// second (`Event::VoiceLevel`), so one every 34 ms.
const LEVEL_STEP_MS: u64 = 34;

/// The model and the voice are ready, Jarvis listens for its name.
fn ready(script: Script) -> Script {
    script
        .after(
            0,
            Event::ModelHealth {
                health: ModelHealth::Ready,
            },
        )
        .after(
            0,
            Event::VoiceHealth {
                health: VoiceHealth::Ready,
            },
        )
        .after(
            0,
            Event::ListenState {
                state: ListenState::Idle,
            },
        )
}

/// A level that rises and falls like a voice: syllables of about 200 ms
/// under a slower phrase envelope, from `peak / 10` to `peak` (0 for a `peak`
/// of 0). No randomness, so a capture is the same at every run.
fn voice_level(step: u64, peak: u64) -> u8 {
    let syllable = step % 6;
    let syllable = if syllable < 3 { syllable } else { 6 - syllable };
    let phrase = step % 30;
    let phrase = if phrase < 15 { phrase } else { 30 - phrase };
    let level = peak * (2 + syllable) * (5 + phrase) / (5 * 20);
    u8::try_from(level.min(100)).unwrap_or(100)
}

/// `count` sound levels, one every [`LEVEL_STEP_MS`].
fn levels(mut script: Script, count: u64, input: u64, output: u64) -> Script {
    for step in 0..count {
        script = script.after(
            LEVEL_STEP_MS,
            Event::VoiceLevel {
                input: voice_level(step, input),
                output: voice_level(step, output),
            },
        );
    }
    script
}

/// The reminder's time: 1 December 2026 at 10:29 in Paris, the day of the
/// demo's clock.
const REST_REMINDER_MS: u64 = 1_796_117_340_000;

/// The weather line's end: 1 December 2026 at 10:12 in Paris.
const REST_WEATHER_END_MS: u64 = 1_796_116_320_000;

/// Jarvis at rest: ready, waiting for « Jarvis », with the weather and the
/// next reminder under the clock.
#[must_use]
pub fn rest() -> Vec<EventEnvelope> {
    ready(Script::new(None))
        .after(
            0,
            Event::HomeChanged {
                lines: vec![
                    HomeEntry {
                        source: PluginId::new("jarvis.weather"),
                        lead: None,
                        text: Localized::en_fr("4 °C, cloudy", "4 °C, nuageux"),
                        until_ms: Some(Timestamp::new(REST_WEATHER_END_MS)),
                        open: Some(HomeOpen::Credit),
                    },
                    HomeEntry {
                        source: PluginId::new("jarvis.reminders"),
                        lead: Some(Localized::en_fr("10:29", "10:29")),
                        text: Localized::en_fr(
                            "Call Alex for dinner",
                            "Appeler Alex pour le dîner",
                        ),
                        until_ms: Some(Timestamp::new(REST_REMINDER_MS)),
                        open: Some(HomeOpen::Window),
                    },
                ],
            },
        )
        .done()
}

/// Listening paused by the user: the conversation is kept.
#[must_use]
pub fn paused() -> Vec<EventEnvelope> {
    ready(Script::new(None))
        .after(
            500,
            Event::ListenState {
                state: ListenState::Paused,
            },
        )
        .done()
}

/// « Jarvis » heard: listening, the microphone level follows the voice for
/// 4 s.
#[must_use]
pub fn listening() -> Vec<EventEnvelope> {
    let script = ready(Script::new(None)).after(
        500,
        Event::ListenState {
            state: ListenState::Active,
        },
    );
    levels(script, 120, 80, 0).done()
}

/// Ready, then « Jarvis » heard and a spoken request that opens `turn`
/// 300 ms later.
pub(super) fn spoken_request(turn: &str, request: &str) -> Script {
    ready(Script::new(None))
        .after(
            0,
            Event::ListenState {
                state: ListenState::Active,
            },
        )
        .turn(turn)
        .after(
            300,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: request.into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
            },
        )
}

/// A request heard, then a wait with no answer text: `turn.working` at
/// 1.5 s, the orb's ring speeds up.
#[must_use]
pub fn thinking() -> Vec<EventEnvelope> {
    spoken_request("turn-8", "Prépare-moi un résumé de la semaine")
        .after(1_500, Event::TurnWorking)
        .done()
}

/// An answer read aloud: `speech.state` on, Jarvis's level follows his
/// voice for 3 s.
#[must_use]
pub fn speaking() -> Vec<EventEnvelope> {
    let script = spoken_request("turn-9", "Quel temps fera-t-il demain ?")
        .after(
            600,
            Event::TurnDelta {
                text: "Demain, ciel voilé le matin, ".into(),
            },
        )
        .after(
            120,
            Event::TurnDelta {
                text: "éclaircies l'après-midi, 14 degrés.".into(),
            },
        )
        // Measured from the end of speech, 430 ms of transcript before
        // `turn.started`: 1.3 s, as the mockup shows.
        .first_sound(150, 1_300);
    levels(script, 90, 0, 70).done()
}

/// The central core's four states in a row: at rest, « Jarvis »
/// heard and a request said, a silent wait (`turn.working`), then the answer
/// read aloud, its first word measured by the core.
#[must_use]
pub fn core_states() -> Vec<EventEnvelope> {
    let script = ready(Script::new(None)).after(
        1_500,
        Event::ListenState {
            state: ListenState::Active,
        },
    );
    let script = levels(script, 45, 80, 0)
        .turn("turn-10")
        .after(
            200,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Résume-moi mes mails de ce matin".into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
            },
        )
        .after(1_500, Event::TurnWorking)
        .after(
            900,
            Event::TurnDelta {
                text: "Trois mails ce matin, dont un de la banque.".into(),
            },
        )
        // The turn started as the speech ended: the first word comes
        // 2,550 ms after both.
        .first_sound(150, 2_550);
    levels(script, 60, 0, 70)
        .after(10, Event::SpeechState { speaking: false })
        .after(
            10,
            Event::TurnEnded {
                status: TurnStatus::Done,
                latency: LatencyStats {
                    first_token_ms: Some(crate::Millis::new(2_400)),
                    first_word_ms: Some(crate::Millis::new(2_550)),
                    total_ms: crate::Millis::new(4_610),
                },
                error: None,
            },
        )
        .done()
}

/// One call of the `jarvis.web` plugin.
fn web_call(
    id: &str,
    tool: &str,
    arguments: Value,
    summary: &str,
) -> impl Fn(Option<Decision>) -> ToolCall {
    tool_call(id, "jarvis.web", tool, arguments, summary)
}

fn planned(call: ToolCall, summary: &str) -> PlannedCall {
    PlannedCall {
        call,
        summary: summary.into(),
        read_only: true,
        reason: None,
        effect: ToolEffect {
            changes: false,
            reversible: true,
            leaves: false,
            ask: ToolAsk::Never,
        },
        needs_validation: false,
        value: None,
        folder: None,
        always: AlwaysOffer::Never,
        connection: None,
    }
}

/// A whole turn with two read-only tools, no card: plan, calls, progress,
/// results, then the answer read aloud.
#[must_use]
pub fn tool_turn() -> Vec<EventEnvelope> {
    let search_call = web_call(
        "call-4",
        "web.search",
        json!({ "query": "horaires piscine municipale dimanche" }),
        "Chercher « horaires piscine municipale dimanche »",
    );
    let read_call = web_call(
        "call-5",
        "web.read",
        json!({ "url": "https://example.org/piscine" }),
        "Lire example.org/piscine",
    );
    let plan = ToolPlan {
        id: PlanId::new("plan-4"),
        calls: vec![
            planned(search_call(None), "chercher les horaires de la piscine"),
            planned(read_call(None), "lire la page de la piscine"),
        ],
        announcement: "Je cherche les horaires de la piscine.".into(),
        untrusted_sources: Vec::new(),
    };
    let result = |id: &str, content: &str| tool_result(id, content, ToolOutcome::Done);
    spoken_request("turn-10", "La piscine est ouverte dimanche ?")
        .after(700, Event::ToolPlan { plan })
        .after(
            5,
            Event::ToolCall {
                call: search_call(Some(Decision::Allow)),
            },
        )
        .after(1, Event::TurnWorking)
        .after(
            900,
            result("call-4", "3 résultats, dont example.org/piscine."),
        )
        .after(
            5,
            Event::ToolCall {
                call: read_call(Some(Decision::Allow)),
            },
        )
        .after(
            400,
            Event::ToolProgress {
                call_id: ToolCallId::new("call-5"),
                message: Some("Lecture de la page".into()),
                progress: None,
                total: None,
            },
        )
        .after(
            600,
            result("call-5", "Dimanche : 9 h – 13 h, bassin sportif seul."),
        )
        .after(
            500,
            Event::TurnDelta {
                text: "Oui, dimanche de 9 h à 13 h, ".into(),
            },
        )
        .after(
            90,
            Event::TurnDelta {
                text: "seulement le bassin sportif.".into(),
            },
        )
        // The turn started as the speech ended: 3,401 ms after both.
        .first_sound(200, 3_401)
        .after(2_400, Event::SpeechState { speaking: false })
        .after(
            10,
            Event::TurnEnded {
                status: TurnStatus::Done,
                // From `turn.started`: the first `turn.delta` 3,111 ms
                // later, `speech.state` on at 3,401 ms, the end at 5,811 ms.
                latency: LatencyStats {
                    first_token_ms: Some(crate::Millis::new(3_111)),
                    first_word_ms: Some(crate::Millis::new(3_401)),
                    total_ms: crate::Millis::new(5_811),
                },
                error: None,
            },
        )
        .done()
}

/// The orb's whole cycle: at rest, « Jarvis » heard, a request
/// said, the wait, the answer read aloud, then more sound and back to rest.
#[must_use]
pub fn orb_cycle() -> Vec<EventEnvelope> {
    let script = ready(Script::new(None)).after(
        1_500,
        Event::ListenState {
            state: ListenState::Active,
        },
    );
    // « Quelle heure est-il à Tokyo ? », 1.5 s of speech.
    let script = levels(script, 45, 80, 0)
        .turn("turn-11")
        .after(
            300,
            Event::TurnStarted {
                input: UserInput::Voice {
                    text: "Quelle heure est-il à Tokyo ?".into(),
                    lang: Lang::Fr,
                },
                lang: Lang::Fr,
            },
        )
        .after(1_500, Event::TurnWorking)
        .after(
            700,
            Event::TurnDelta {
                text: "À Tokyo, il est ".into(),
            },
        )
        .after(
            100,
            Event::TurnDelta {
                text: "23 h 42.".into(),
            },
        )
        .after(200, Event::SpeechState { speaking: true })
        // The answer is whole: the turn ends while the voice reads it, and
        // `speech.state` goes off after its last sound (`end_turn`).
        .after(
            10,
            Event::TurnEnded {
                status: TurnStatus::Done,
                // From `turn.started`: the first `turn.delta` 2,200 ms
                // later, `speech.state` on at 2,500 ms, the end at 2,510 ms.
                latency: LatencyStats {
                    first_token_ms: Some(crate::Millis::new(2_200)),
                    first_word_ms: Some(crate::Millis::new(2_500)),
                    total_ms: crate::Millis::new(2_510),
                },
                error: None,
            },
        );
    // The answer read aloud, 2 s.
    let script = levels(script, 60, 0, 70).after(10, Event::SpeechState { speaking: false });
    // A second of silence in the follow-up window, then 0.6 s of speech.
    let script = levels(script, 30, 0, 0);
    let script = levels(script, 18, 60, 0);
    script
        .after(
            900,
            Event::ListenState {
                state: ListenState::Idle,
            },
        )
        .done()
}

/// Telemetry once a second while the HUD is visible (§6.7): the GPU busy
/// for an answer, then back to rest.
#[must_use]
pub fn telemetry() -> Vec<EventEnvelope> {
    let mut script = ready(Script::new(None));
    let gpu = [1.0, 1.5, 64.0, 92.5, 88.0, 40.0, 2.0, 1.0];
    for (gpu_percent, second) in gpu.into_iter().zip(0_u32..) {
        let busy = gpu_percent > 10.0;
        script = script.after(
            if second == 0 { 0 } else { 1_000 },
            Event::TelemetryTick {
                vram_used_mib: Some(crate::Mib::new(if busy { 17_400 } else { 15_200 })),
                vram_total_mib: Some(crate::Mib::new(24_576)),
                gpu_percent: Some(gpu_percent),
                gpu_name: None,
                cpu_percent: Some(if busy { 46.0 } else { 3.0 }),
                online: Some(true),
                tokens_per_second: Some(31.5),
                last_first_token_ms: Some(crate::Millis::new(420)),
                last_first_word_ms: Some(crate::Millis::new(780)),
                context_used_tokens: 6_144 + 256 * second,
                context_max_tokens: 32_768,
            },
        );
    }
    script.done()
}
