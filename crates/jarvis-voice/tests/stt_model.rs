//! Nemotron 3.5 ASR Streaming through the streaming transducer, on replayed
//! files of `jarvis-bench`'s CI corpus: a French sentence, an English one,
//! and a final text that does not depend on how the audio is cut.
//!
//! Ignored by default, and left out of CI's run of the ignored tests: the
//! model is 653 MB unpacked per system, more than the CI cache can spare.
//! They run on the bench machine, with the model of `models.lock` installed
//! by `jarvis-models`:
//!
//! ```text
//! JARVIS_TEST_STT_MODEL=<models>/nemotron-3.5-asr-streaming-1120ms-int8 \
//!     cargo nextest run -p jarvis-voice --run-ignored only -E 'binary(stt_model)'
//! ```
//!
//! The folder keeps its name from `models.lock`: the tests load the model
//! as Jarvis does, with [`StreamingTransducer::load`] on its parent.

use std::path::{Path, PathBuf};
use std::time::Duration;

use jarvis_voice::{
    SAMPLE_RATE, STT_MODEL_ID, StreamingTransducer, SttEngine, SystemPriority, Transcript,
};

const CORPUS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../jarvis-bench/corpus/ci");

/// 20 ms, as the microphone gives them.
const FRAME: usize = SAMPLE_RATE as usize / 50;

fn model_dir() -> PathBuf {
    std::env::var_os("JARVIS_TEST_STT_MODEL")
        .map_or_else(|| panic!("set JARVIS_TEST_STT_MODEL"), PathBuf::from)
}

/// The model, loaded as Jarvis loads it, on this test's thread.
#[allow(clippy::unwrap_used, reason = "test helper")]
fn transducer() -> StreamingTransducer {
    let dir = model_dir();
    assert_eq!(
        dir.file_name().and_then(|name| name.to_str()),
        Some(STT_MODEL_ID),
        "JARVIS_TEST_STT_MODEL names the model's folder as jarvis-models installs it"
    );
    StreamingTransducer::load(dir.parent().unwrap(), &SystemPriority).unwrap()
}

#[allow(clippy::unwrap_used, reason = "test helper")]
fn wav(name: &str) -> Vec<f32> {
    let path = Path::new(CORPUS).join(name);
    let wave = sherpa_onnx::Wave::read(path.to_str().unwrap()).unwrap();
    assert_eq!(wave.sample_rate(), SAMPLE_RATE.cast_signed());
    wave.samples().to_vec()
}

/// Feeds `samples` in blocks of `block`, then 1.5 s of silence (more than
/// the 800 ms end silence, less than the 2.4 s of rule 1), then ends the
/// audio; returns every transcript in order.
#[allow(clippy::unwrap_used, reason = "test helper")]
fn replay(engine: &mut impl SttEngine, samples: &[f32], block: usize) -> Vec<Transcript> {
    let mut out = Vec::new();
    for piece in samples.chunks(block) {
        out.extend(engine.accept(piece).unwrap());
    }
    let silence = vec![0.0; SAMPLE_RATE as usize * 3 / 2];
    for piece in silence.chunks(FRAME) {
        out.extend(engine.accept(piece).unwrap());
    }
    out.extend(engine.finish().unwrap());
    out
}

fn finals(transcripts: &[Transcript]) -> Vec<String> {
    transcripts
        .iter()
        .filter(|t| t.is_final)
        .map(|t| t.text.clone())
        .collect()
}

/// Lowercase words without punctuation.
fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric() && c != '\'')
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect()
}

fn assert_heard(transcripts: &[Transcript], expected: &[&str]) {
    let finals = finals(transcripts);
    assert_eq!(finals.len(), 1, "one sentence, one final text: {finals:?}");
    let heard = words(&finals[0]);
    for word in expected {
        assert!(heard.iter().any(|w| w == word), "{word:?} not in {heard:?}");
    }
    assert!(
        transcripts.iter().any(|t| !t.is_final),
        "partial texts come before the final one"
    );
}

#[test]
#[ignore = "needs the Nemotron model (JARVIS_TEST_STT_MODEL)"]
fn a_french_sentence_is_transcribed() {
    let mut engine = transducer();
    let transcripts = replay(&mut engine, &wav("fr-lights.wav"), FRAME);
    // « Éteins la lumière du salon, s'il te plaît. » (`fr-timer.wav` is
    // heard « Jarvi, mais un minut heure de trois minutes »: JAR-76
    // measures spoken commands.)
    assert_heard(&transcripts, &["éteins", "lumière", "salon"]);
}

#[test]
#[ignore = "needs the Nemotron model (JARVIS_TEST_STT_MODEL)"]
fn an_english_sentence_is_transcribed() {
    let mut engine = transducer();
    let transcripts = replay(&mut engine, &wav("en-weather.wav"), FRAME);
    // « Jarvis, what is the weather like tomorrow? »
    assert_heard(&transcripts, &["what", "weather", "tomorrow"]);
}

#[test]
#[ignore = "needs the Nemotron model (JARVIS_TEST_STT_MODEL)"]
fn the_final_text_does_not_depend_on_how_the_audio_is_cut() {
    let samples = wav("fr-reminder.wav");
    let mut engine = transducer();
    let reference = finals(&replay(&mut engine, &samples, FRAME));
    assert_eq!(reference.len(), 1, "{reference:?}");
    // The same engine after `finish`, given the whole file at once: the
    // same final text. (A replay takes 10 to 20 s on the reference machine
    // under load: three keep the test within its 90 s.)
    assert_eq!(
        finals(&replay(&mut engine, &samples, samples.len())),
        reference
    );
    // A reset in the middle of another sentence drops it: nothing of it
    // reaches the next final text.
    let other = wav("en-weather.wav");
    for piece in other[..other.len() / 2].chunks(FRAME) {
        engine.accept(piece).unwrap();
    }
    engine.reset();
    assert_eq!(finals(&replay(&mut engine, &samples, FRAME)), reference);
}

/// Processor time this process used so far, from `/proc/self/stat`
/// (`utime` and `stime`, in clock ticks, `proc_pid_stat(5)`).
#[cfg(target_os = "linux")]
#[allow(clippy::unwrap_used, reason = "test helper")]
fn process_cpu() -> Duration {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    // The fields after the command name, which ends with the last `)`.
    let fields: Vec<&str> = stat[stat.rfind(')').unwrap() + 2..]
        .split_whitespace()
        .collect();
    let ticks: u64 = fields[11].parse::<u64>().unwrap() + fields[12].parse::<u64>().unwrap();
    Duration::from_millis(ticks * 1_000 / rustix::param::clock_ticks_per_second())
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs the Nemotron model (JARVIS_TEST_STT_MODEL)"]
fn a_loaded_engine_costs_no_processor_time_at_rest() {
    let mut engine = transducer();
    // A sentence, then rest: ONNX Runtime's threads may spin a moment after
    // their last work (its `allow_spinning` default) before they sleep.
    replay(&mut engine, &wav("en-weather.wav"), FRAME);
    std::thread::sleep(Duration::from_millis(500));
    let before = process_cpu();
    std::thread::sleep(Duration::from_secs(2));
    let used = process_cpu().saturating_sub(before);
    // A loaded engine that nothing feeds does no work: 60 ms in 2 s, 3 % of
    // one core, leaves room for the process's other threads and the clock
    // tick. It checks that the engine owns no busy thread, not ENF-02,
    // which is judged on the target machines, not on the reference one.
    assert!(used <= Duration::from_millis(60), "{used:?} in 2 s at rest");
    drop(engine);
}
