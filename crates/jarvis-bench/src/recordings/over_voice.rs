//! A trap's sentence said over Jarvis's voice, in a conversation: the user
//! cuts Jarvis and goes on speaking. The voice that stands for Jarvis's
//! plays from the scene's start through a simulated room
//! ([`crate::echo::Scene`], the echo bench's defaults: 80 ms, a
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

/// Peak of the mixed room and echo: what is louder is lowered to it.
const HEADROOM: f32 = 0.9;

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

/// `voice` replayed with `room` behind it (or `&[]` for the voice alone),
/// without a user speaking: a barge-in here is a wrong stop.
pub fn without_user(listening: &mut OfflineListening, voice: &Voice, room: &[f32]) -> OverVoice {
    let scene = mix_room(&voice.played, room, &voice.mixing);
    play_scene(listening, voice, &scene).over
}

/// `played` through the room's echo, mixed with `room` at its recorded
/// level rather than scaling Jarvis's echo down to the room's noise floor.
fn mix_room(played: &[f32], room: &[f32], mixing: &Mixing) -> Scene {
    let mut scene = Scene::mix(played, &[], 0, mixing);
    if room.is_empty() {
        return scene;
    }
    let room = &room[..room.len().min(scene.mic.len())];
    for (&ambient, sample) in room.iter().zip(&mut scene.mic) {
        *sample += ambient;
    }
    let peak = scene.mic.iter().fold(0.0_f32, |max, &s| max.max(s.abs()));
    if peak > HEADROOM {
        let scale = HEADROOM / peak;
        for sample in &mut scene.mic {
            *sample *= scale;
        }
    }
    scene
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
    play_scene(listening, voice, &scene)
}

fn play_scene(listening: &mut OfflineListening, voice: &Voice, scene: &Scene) -> Played {
    let mut mic = cancel(scene, &voice.settings, FRAME_SAMPLES);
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
        if sounding && at >= scene.played.len() {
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

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{HEADROOM, Mixing, Room, Scene, mix_room};

    fn mixing() -> Mixing {
        Mixing {
            room: Room {
                delay: Duration::from_millis(10),
                rt60: Duration::from_millis(50),
            },
            voice_to_echo_db: 0.0,
            noise_floor_dbfs: -120.0,
        }
    }

    #[expect(clippy::cast_precision_loss, reason = "a short test signal")]
    fn tone(len: usize, amplitude: f32) -> Vec<f32> {
        (0..len)
            .map(|i| (i as f32 * 0.05).sin() * amplitude)
            .collect()
    }

    #[test]
    fn a_quiet_room_keeps_jarvis_s_echo_at_full_level_and_cuts_a_longer_room() {
        let mixing = mixing();
        let played = tone(1_600, 0.3);
        let alone = mix_room(&played, &[], &mixing);
        assert_eq!(alone, Scene::mix(&played, &[], 0, &mixing));

        let quiet_room = tone(played.len() * 4, 0.001);
        let mixed = mix_room(&played, &quiet_room, &mixing);
        assert_eq!(mixed.mic.len(), alone.mic.len());
        let alone_peak = alone.mic.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
        let mixed_peak = mixed.mic.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
        assert!((mixed_peak - alone_peak).abs() < 0.01);

        let loud_room = vec![0.8_f32; played.len()];
        let capped = mix_room(&played, &loud_room, &mixing);
        let capped_peak = capped.mic.iter().fold(0.0_f32, |m, &s| m.max(s.abs()));
        assert!(capped_peak <= HEADROOM + 1e-6);
    }
}
