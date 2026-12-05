//! Measures the processor time of speech detection (ENF-02: CPU < 3 % at
//! rest), Silero VAD v5 through the [`SpeechDetector`].
//!
//! ```text
//! cargo run -p jarvis-voice --example vad_cpu -- <silero_vad.onnx> <seconds> [recording.wav]
//! ```
//!
//! It reads `<seconds>` of audio as fast as it can: the recording, looped,
//! or the room at rest (noise at -60 dBFS) without one. Time it (`time` in
//! the shell): the processor seconds divided by `<seconds>` are the share of
//! one core speech detection takes in real time. Run it with `0` seconds
//! too, to subtract the model's loading. The Rust code may be a debug build:
//! the work is in ONNX Runtime, linked already optimized.

#[path = "../tests/support/audio.rs"]
mod audio;
#[path = "../tests/support/silero.rs"]
mod silero;

use std::path::Path;
use std::time::Instant;

use anyhow::{Context as _, bail};
use jarvis_voice::{SAMPLE_RATE, SileroVad, SpeechDetector};

/// Blocks of 100 ms, as the microphone gives them.
const BLOCK: usize = 1_600;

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
        Some(path) => {
            let wave = sherpa_onnx::Wave::read(path).context("the recording reads")?;
            if wave.sample_rate() != SAMPLE_RATE.cast_signed() {
                bail!(
                    "the recording must be at {SAMPLE_RATE} Hz, not {}",
                    wave.sample_rate()
                );
            }
            wave.samples().to_vec()
        }
        None => audio::noise(SAMPLE_RATE as usize, 0.001),
    };
    if audio.is_empty() {
        bail!("the recording holds no sample");
    }
    let vad = SileroVad::open(Path::new(model), &silero::vad_settings())?;
    let mut detector = SpeechDetector::new(vad, &silero::detector_settings())?;

    let started = Instant::now();
    let (mut events, mut found) = (Vec::new(), 0);
    // Exactly `seconds` of audio, the recording looped.
    let mut left = usize::try_from(u64::from(seconds) * u64::from(SAMPLE_RATE))?;
    while left > 0 {
        for block in audio.chunks(BLOCK) {
            let block = &block[..block.len().min(left)];
            detector.push(block, &mut events);
            found += events.len();
            events.clear();
            left -= block.len();
            if left == 0 {
                break;
            }
        }
    }
    let elapsed = started.elapsed().as_secs_f64();
    let share = if seconds == 0 {
        0.0
    } else {
        100.0 * elapsed / f64::from(seconds)
    };
    println!("{seconds} s of audio in {elapsed:.2} s ({share:.2} % of real time), {found} events");
    Ok(())
}
