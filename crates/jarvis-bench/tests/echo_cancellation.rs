//! Acceptance test of echo cancellation (JAR-103): on a mix of files, the
//! echo of Jarvis's voice is strongly reduced and a person's voice is kept.
//!
//! Jarvis's voice is three French sentences of the CI corpus (Piper's
//! `siwis` voice), played through a simulated room; the person is the
//! English sentence of another voice (`kristin`), said over Jarvis from 3 s.
//! The word error rate on real recordings is measured by the bench, with a
//! model CI does not have (`docs/research/echo-bench.md`).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::path::Path;
use std::time::Duration;

use jarvis_bench::corpus::{self, Recording};
use jarvis_bench::echo::{self, Mixing, Room, Scene};
use jarvis_bench::wav::{SAMPLE_RATE, sample_at};
use jarvis_voice::CancellerSettings;

const CI_CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/corpus/ci");

/// The speech of a recording's utterances, without the silences around.
fn speech(recording: &Recording) -> Vec<f32> {
    recording
        .utterances
        .iter()
        .flat_map(|u| {
            recording.samples[sample_at(u.start)..sample_at(u.end)]
                .iter()
                .copied()
        })
        .collect()
}

/// Jarvis's three sentences 0.3 s apart, the person's sentence, and the
/// room: one convolution for both mixes, the costly part of the test.
struct Sources {
    played: Vec<f32>,
    echo: Vec<f32>,
    voice: Vec<f32>,
    room: Room,
}

impl Sources {
    fn load() -> Self {
        let recordings = corpus::load(Path::new(CI_CORPUS)).unwrap();
        let find = |name: &str| recordings.iter().find(|r| r.name == name).unwrap();
        let mut played = Vec::new();
        for name in ["fr-reminder.wav", "fr-lights.wav", "fr-timer.wav"] {
            played.extend(speech(find(name)));
            played.extend(std::iter::repeat_n(0.0, sample_at(0.3)));
        }
        let room = Room {
            delay: Duration::from_millis(80),
            rt60: Duration::from_millis(300),
        };
        Self {
            echo: room.echo_of(&played),
            played,
            voice: speech(find("en-weather.wav")),
            room,
        }
    }

    fn scene(&self, voice_to_echo_db: f64) -> Scene {
        let mixing = Mixing {
            room: self.room,
            voice_to_echo_db,
            noise_floor_dbfs: -65.0,
        };
        Scene::with_echo(
            &self.played,
            &self.echo,
            &self.voice,
            sample_at(3.0),
            &mixing,
        )
    }
}

const SETTINGS: CancellerSettings = CancellerSettings {
    tail: Duration::from_millis(1_100),
};

/// Blocks of 20 ms: the listening thread reads the capture at its pace.
const READ: usize = SAMPLE_RATE as usize / 50;

/// The echo alone loses more than 15 dB (25.7 and 23.2 dB measured), the
/// person's voice keeps its level within 10 dB (-3.0 and -4.3 dB measured)
/// and stands out of what is left of the echo by 6 dB more than before
/// (+19.9 and +9.0 dB measured). A waveform comparison would not do: AEC3's
/// suppressor applies a gain per frequency, which keeps speech
/// intelligible but changes its waveform; the word error rate is the
/// bench's (`docs/research/echo-bench.md`).
#[test]
#[allow(clippy::print_stdout, reason = "the measures, shown with --no-capture")]
fn the_echo_is_strongly_reduced_and_the_voice_kept() {
    let sources = Sources::load();
    for voice_to_echo_db in [0.0, -10.0] {
        let scene = sources.scene(voice_to_echo_db);
        let out = echo::cancel(&scene, &SETTINGS, READ);
        // The echo alone, after AEC3's first second to converge.
        let alone = sample_at(1.0)..sample_at(3.0);
        let voice = scene.voice_span.clone();
        let erle = echo::erle_db(&scene.mic, &out, alone.clone());
        let kept = echo::level_db(&out, voice.clone(), &scene.voice, voice.clone());
        let before = echo::level_db(&scene.mic, voice.clone(), &scene.mic, alone.clone());
        let after = echo::level_db(&out, voice, &out, alone);
        println!(
            "voice/echo {voice_to_echo_db} dB: ERLE {erle:.1} dB, voice kept {kept:.1} dB, \
             voice over echo {before:.1} -> {after:.1} dB"
        );
        assert!(erle > 15.0, "ERLE {erle:.1} dB");
        assert!(kept > -10.0, "voice kept {kept:.1} dB");
        assert!(
            after > before + 6.0,
            "voice over echo {before:.1} -> {after:.1} dB"
        );
    }
}
