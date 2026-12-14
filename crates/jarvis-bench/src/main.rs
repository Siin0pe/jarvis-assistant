//! `jarvis-bench`: replays a corpus into a speech engine and writes a
//! report.
//!
//! ```text
//! jarvis-bench stt --corpus crates/jarvis-bench/corpus/ci --out reports --load-cpu 4
//! jarvis-bench tts --answers crates/jarvis-bench/corpus/tts/answers.jsonl --out reports \
//!     --engine pocket --model <dir> --voice en=<wav> --threads 2
//! jarvis-bench stt --corpus <dir> --out reports --engine transducer \
//!     --model <models>/nemotron-3.5-asr-streaming-560ms-int8 --threads 2
//! jarvis-bench stt --corpus <dir> --out reports --engine canary --lang fr \
//!     --model <models>/canary-180m-flash-int8 --vad-model <models>/silero-vad-v5/silero_vad.onnx
//! jarvis-bench chain idle --recording <wav> --vad-model <models>/silero-vad-v6/silero_vad.onnx \
//!     --kws-model <models>/kws-zipformer-gigaspeech-3.3m --out reports
//! jarvis-bench chain stop --answers crates/jarvis-bench/corpus/tts/answers.jsonl \
//!     --voice-model <a VITS voice folder> --out reports
//! jarvis-bench samples --models <models> --out samples
//! jarvis-bench recordings --session <dir> --models <models> --recognition light,medium,heavy --out reports
//! ```
//!
//! Measure one thing at a time, with no compilation running: the report
//! gives the background load, but cannot tell a build from a bench.

#![forbid(unsafe_code)]
use clap::{Parser, Subcommand};

mod stt_command;
mod tts_command;

#[derive(Debug, Parser)]
#[command(
    version,
    about = "Jarvis voice benches: replay audio files and measure an engine"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Speech recognition: word error rate, delays, real-time factor, CPU
    /// and memory.
    Stt(stt_command::SttArgs),
    /// Speech synthesis: time to the first sound, gaps between sentences,
    /// real-time factor, CPU and memory.
    Tts(tts_command::TtsArgs),
    /// Speech detection: start and end of speech, triggers on noise, time
    /// per frame.
    Vad(jarvis_bench::vad::VadArgs),
    /// The voice chain prototype: CPU of the listening chain at rest, and
    /// the delay from `tts.stop()` to silence.
    Chain(jarvis_bench::chain::ChainArgs),
    /// Echo cancellation: Jarvis's voice through a simulated room under a
    /// person's voice, cleaned by the canceller; echo removed, voice kept,
    /// and corpora for `stt` to measure the word error rate.
    Echo(jarvis_bench::echo::run::EchoArgs),
    /// Voice samples: the voice test's sentence spoken with each voice of
    /// `models.lock`, one WAV per voice.
    Samples(jarvis_bench::samples::SamplesArgs),
    /// The listening chain on a person's recording sessions: wakes on the
    /// name, on traps and on the room, word error rate in a conversation,
    /// real-time factor, per recognition model. Counts only in the report.
    Recordings(jarvis_bench::recordings::RecordingsArgs),
}

fn main() -> anyhow::Result<()> {
    let filter = tracing_subscriber::EnvFilter::builder()
        .with_default_directive(tracing::level_filters::LevelFilter::INFO.into())
        .from_env()?;
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();
    match Cli::parse().command {
        Command::Stt(args) => stt_command::stt(&args),
        Command::Tts(args) => tts_command::tts(&args),
        Command::Vad(args) => jarvis_bench::vad::run(&args),
        Command::Chain(args) => jarvis_bench::chain::run(&args),
        Command::Echo(args) => jarvis_bench::echo::run::run(&args),
        Command::Samples(args) => jarvis_bench::samples::run(&args),
        Command::Recordings(args) => jarvis_bench::recordings::run(&args),
    }
}
