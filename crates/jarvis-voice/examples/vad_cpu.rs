//! Measures the processor time of speech detection (ENF-02: CPU < 3 % at
//! rest), Silero VAD v5 through the [`SpeechDetector`].
//!
//! ```text
//! cargo run --release -p jarvis-voice --example vad_cpu -- <silero_vad.onnx> <seconds> [recording.wav]
//! ```
//!
//! It reads `<seconds>` of audio as fast as it can: the recording, looped,
//! or the room at rest (noise at -60 dBFS) without one. Run it under
//! `/usr/bin/time`: the processor seconds divided by `<seconds>` are the
//! share of one core speech detection takes in real time. Run it with
//! `0` seconds too, to subtract the model's loading.

use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{Context as _, bail};
use jarvis_voice::{
    SAMPLE_RATE, SileroVad, SileroVadSettings, SpeechDetector, SpeechDetectorSettings,
};

#[expect(clippy::print_stdout, reason = "the example prints its measure")]
fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (model, seconds, recording) = match args.as_slice() {
        [model, seconds] => (model, seconds, None),
        [model, seconds, recording] => (model, seconds, Some(recording)),
        _ => bail!("usage: vad_cpu <silero_vad.onnx> <seconds> [recording.wav]"),
    };
    let seconds: u32 = seconds.parse().context("seconds")?;
    let audio = match recording {
        Some(path) => sherpa_onnx::Wave::read(path)
            .context("the recording reads")?
            .samples()
            .to_vec(),
        None => room(),
    };
    // sherpa-onnx's defaults, as the tests use; the bench (JAR-84) chooses.
    let vad = SileroVad::open(
        Path::new(model),
        &SileroVadSettings {
            threshold: 0.5,
            min_silence: Duration::from_millis(500),
            min_speech: Duration::from_millis(250),
            max_speech: Duration::from_secs(20),
            threads: 1,
        },
    )?;
    let mut detector = SpeechDetector::new(
        vad,
        &SpeechDetectorSettings {
            history: Duration::from_secs(10),
            pre_speech: Duration::from_millis(500),
        },
    )?;
    let total = usize::try_from(seconds * SAMPLE_RATE)?;
    let started = Instant::now();
    let mut events = Vec::new();
    let mut fed = 0;
    // Blocks of 100 ms, as the microphone gives them.
    for block in audio.chunks(1_600).cycle().take(total.div_ceil(1_600)) {
        detector.push(block, &mut events);
        fed += block.len();
    }
    let elapsed = started.elapsed();
    #[expect(clippy::cast_precision_loss, reason = "a measure")]
    let audio_s = fed as f64 / f64::from(SAMPLE_RATE);
    println!(
        "{audio_s:.0} s of audio in {:.2} s ({:.2} % of real time), {} events",
        elapsed.as_secs_f64(),
        if audio_s > 0.0 {
            100.0 * elapsed.as_secs_f64() / audio_s
        } else {
            0.0
        },
        events.len()
    );
    Ok(())
}

/// One second of a quiet room: noise at -60 dBFS RMS.
fn room() -> Vec<f32> {
    let mut state: u32 = 0x9E37_79B9;
    (0..SAMPLE_RATE)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            #[expect(clippy::cast_precision_loss, reason = "noise needs no precision")]
            let uniform = state as f32 / u32::MAX as f32;
            (uniform * 2.0 - 1.0) * 0.001_73
        })
        .collect()
}
