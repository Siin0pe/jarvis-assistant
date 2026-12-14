//! A trap's sentence said over Jarvis's voice, in a conversation: the user
//! cuts Jarvis and goes on speaking. The voice that stands for Jarvis's
//! plays from the scene's start through a simulated room
//! ([`Scene`](crate::echo::Scene), the echo bench's defaults: 80 ms, a
//! 300 ms reverberation, the voice as loud as the echo), the sentence
//! starts [`OVER_AT`] later, and Jarvis's
//! [`EchoCanceller`](jarvis_voice::EchoCanceller) cleans the microphone
//! before the listening chain hears it, told what Jarvis says and when his
//! voice sounds. Jarvis stops [`STOP_AFTER`] after the barge-in, as the
//! core cuts him: a first replay finds the barge-in, a second plays the
//! voice cut there.

use std::time::{Duration, Instant};

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use jarvis_voice::{CancellerSettings, FRAME_SAMPLES, Listen, OfflineListening};

use crate::echo::{Mixing, Room, Scene, cancel};
use crate::wav;

/// When the user starts speaking over Jarvis, in seconds: after the echo
/// canceller's first second.
pub const OVER_AT: f64 = 1.5;

/// From the barge-in to Jarvis's silence: the voice stops within 100 ms
/// (§6.1).
pub const STOP_AFTER: Duration = Duration::from_millis(100);

/// Silence after each scene, as for every recording
/// ([`PAD`](super::PAD)).
const PAD_S: f64 = 3.0;

/// Jarvis's voice, its words, and the room it is heard through.
#[derive(Debug, Clone)]
pub struct Voice {
    /// What the loudspeaker plays.
    pub played: Vec<f32>,
    /// What it says, as the recognizer reads it alone: what the echo filter
    /// is told.
    pub text: String,
    mixing: Mixing,
    settings: CancellerSettings,
}

impl Voice {
    /// `played`, saying `text`, through the echo bench's room.
    #[must_use]
    pub fn new(played: Vec<f32>, text: String) -> Self {
        Self {
            played,
            text,
            mixing: Mixing {
                room: Room {
                    delay: Duration::from_millis(80),
                    rt60: Duration::from_millis(300),
                },
                voice_to_echo_db: 0.0,
                noise_floor_dbfs: -65.0,
            },
            settings: CancellerSettings {
                tail: Duration::from_millis(1_100),
            },
        }
    }
}

/// What a sentence said over Jarvis gave.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverVoice {
    /// The user's words cut Jarvis (`voice.bargein`).
    pub barged: bool,
    /// The transcripts, in order.
    pub heard: Vec<String>,
}

/// `sentence` said over `voice` in a conversation, Jarvis cut once the
/// barge-in comes.
pub fn replay(listening: &mut OfflineListening, voice: &Voice, sentence: &[f32]) -> OverVoice {
    let first = play(listening, voice, &voice.played, sentence);
    let Some(barge_at) = first.barge_at else {
        return first.over;
    };
    let cut = (barge_at + wav::sample_at(STOP_AFTER.as_secs_f64())).min(voice.played.len());
    play(listening, voice, &voice.played[..cut], sentence).over
}

/// One replay: what it gave, and the sample the barge-in came at.
struct Played {
    over: OverVoice,
    barge_at: Option<usize>,
}

fn play(
    listening: &mut OfflineListening,
    voice: &Voice,
    played: &[f32],
    sentence: &[f32],
) -> Played {
    let scene = Scene::mix(played, sentence, wav::sample_at(OVER_AT), &voice.mixing);
    let mut mic = cancel(&scene, &voice.settings, FRAME_SAMPLES);
    mic.resize(mic.len() + wav::sample_at(PAD_S), 0.0);
    let turn = TurnId::new("over-voice");
    let started = Instant::now();
    listening.speaks(&turn, &voice.text, Lang::Fr, started);
    let mut sounding = true;
    let mut out = Vec::new();
    let mut played_out = Played {
        over: OverVoice::default(),
        barge_at: None,
    };
    let mut at = 0;
    for block in mic.chunks(FRAME_SAMPLES) {
        let audio_ms = u64::try_from(at).unwrap_or(u64::MAX).saturating_mul(1_000)
            / u64::from(wav::SAMPLE_RATE);
        let now = started + Duration::from_millis(audio_ms);
        if sounding && at >= played.len() {
            listening.silent(&turn, now);
            sounding = false;
        }
        listening.read(block, audio_ms, now, Listen::Requests, &mut out);
        at += block.len();
        for event in out.drain(..) {
            match event {
                VoiceEvent::BargeIn => {
                    played_out.over.barged = true;
                    played_out.barge_at.get_or_insert(at);
                }
                VoiceEvent::Final { text, .. } => played_out.over.heard.push(text),
                _ => {}
            }
        }
    }
    if sounding {
        listening.silent(&turn, started + Duration::from_secs_f64(wav::seconds(at)));
    }
    played_out
}
