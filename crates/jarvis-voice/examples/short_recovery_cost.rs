//! The cost of a short take's recovery (JAR-126) on the listening thread,
//! measured for four ways of running it while the stream goes on, and the
//! stream alone (`none`):
//!
//! - `inline`: decoded at once on the listening thread (JAR-98);
//! - `chunked`: one chunk of the take decoded per block of the stream, on
//!   the listening thread (kept);
//! - `batched`: as `chunked`, a chunk of the take decoded with the stream's
//!   in one call;
//! - `second`: a second recognizer on a thread of its own.
//!
//! The take's audio copies the transducer's (`short_stream`), and both of
//! its tries are decoded: the worst case.
//!
//! The stream is fed real speech at the microphone's pace; a recovery is
//! asked at 10 s, then every 15 s. Measured: the recovery's time from
//! request to text, and the listening thread's lag behind the microphone.
//!
//! On the bench machine, built in release (JAR-126's numbers are in
//! `docs/research/stt-bench.md`):
//!
//! ```text
//! JARVIS_TEST_STT_MODEL=<models>/nemotron-3.5-asr-streaming-1120ms-int8 \
//! JARVIS_TEST_SHORT_WORDS=<folder of clips> \
//! JARVIS_TEST_SPEECH=<a 16 kHz mono WAV of speech, 30 s or more> \
//!     cargo run --release -p jarvis-voice --example short_recovery_cost
//! ```
//!
//! `JARVIS_TEST_WAY` runs one way only (`none`, `inline`, `chunked`,
//! `batched`, `second`); `JARVIS_TEST_SECOND_THREADS` sets the second
//! recognizer's threads (3).

// A bench run by hand on the bench machine, as a test is: it panics on a
// missing model or file rather than handling it.
#![expect(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::cast_possible_truncation,
    reason = "a bench that prints its measures"
)]

use std::path::PathBuf;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use jarvis_voice::{SAMPLE_RATE, TransducerFiles, TransducerSettings};
use sherpa_onnx::{OnlineRecognizer, OnlineRecognizerConfig, OnlineStream};

#[path = "../tests/support/audio.rs"]
mod audio;

const RATE: i32 = SAMPLE_RATE.cast_signed();
/// 20 ms, as the microphone gives them.
const FRAME: usize = 320;
/// A recovery asked every 15 s of the stream, from 10 s: the stream has the
/// time to catch up between two, as between two utterances.
const EVERY: Duration = Duration::from_secs(15);
const FIRST: Duration = Duration::from_secs(10);

fn env(name: &str) -> PathBuf {
    std::env::var_os(name).map_or_else(|| panic!("set {name}"), PathBuf::from)
}

fn recognizer(threads: i32) -> OnlineRecognizer {
    // The product's files and settings (`StreamingTransducer::open`).
    let files = TransducerFiles::in_dir(&env("JARVIS_TEST_STT_MODEL")).unwrap();
    let settings = TransducerSettings::NEMOTRON;
    let path = |file: &std::path::Path| Some(file.to_str().unwrap().to_owned());
    let mut config = OnlineRecognizerConfig::default();
    config.model_config.transducer.encoder = path(&files.encoder);
    config.model_config.transducer.decoder = path(&files.decoder);
    config.model_config.transducer.joiner = path(&files.joiner);
    config.model_config.tokens = path(&files.tokens);
    config.model_config.num_threads = threads;
    config.model_config.provider = Some("cpu".to_owned());
    config.decoding_method = Some("greedy_search".to_owned());
    config.enable_endpoint = true;
    config.rule1_min_trailing_silence = settings.silence_without_text.as_secs_f32();
    config.rule2_min_trailing_silence = settings.end_silence.as_secs_f32();
    config.rule3_min_utterance_length = settings.max_utterance.as_secs_f32();
    OnlineRecognizer::create(&config).unwrap()
}

/// The audio a recovery decodes, as the transducer's `short_stream` builds it: 300 ms,
/// then the take and 200 ms `copies` times, then 1.5 s.
fn short_audio(take: &[f32], copies: usize) -> Vec<f32> {
    let ms = |n: usize| vec![0.0; n * 16];
    let mut audio = ms(300);
    for _ in 0..copies {
        audio.extend_from_slice(take);
        audio.extend(ms(200));
    }
    audio.extend(ms(1_500));
    audio
}

/// A stream holding a recovery's audio (both tries, the worst case: 2 then
/// 3 copies), ready to decode.
fn short_streams(recognizer: &OnlineRecognizer, take: &[f32]) -> Vec<OnlineStream> {
    [2, 3]
        .into_iter()
        .map(|copies| {
            let stream = recognizer.create_stream();
            stream.set_option("language", "fr");
            stream.accept_waveform(RATE, &short_audio(take, copies));
            stream.input_finished();
            stream
        })
        .collect()
}

fn decode_all(recognizer: &OnlineRecognizer, stream: &OnlineStream) -> String {
    while recognizer.is_ready(stream) {
        recognizer.decode(stream);
    }
    recognizer
        .get_result(stream)
        .map(|r| r.text)
        .unwrap_or_default()
}

/// The resident memory in MB, read on Linux only (`/proc`); 0 elsewhere.
fn rss_mb() -> u64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|kb| kb.split_whitespace().next()?.parse::<u64>().ok())
        .map_or(0, |kb| kb / 1_024)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Way {
    /// No recovery: the stream alone.
    None,
    Inline,
    Second,
    Chunked,
    /// As `Chunked`, but a chunk of the recovery ready with one of the
    /// stream is decoded with it, in one call (`decode_multiple_streams`).
    Batched,
}

/// A recovery under way.
struct Pending {
    asked: Instant,
    streams: Vec<OnlineStream>,
}

#[derive(Debug, Default)]
struct Report {
    recoveries: Vec<Duration>,
    lags: Vec<Duration>,
    longest_block: Duration,
}

fn percentile(values: &mut [Duration], p: f64) -> Duration {
    values.sort();
    if values.is_empty() {
        return Duration::ZERO;
    }
    #[expect(
        clippy::cast_sign_loss,
        clippy::cast_precision_loss,
        reason = "an index in a short list"
    )]
    let index = ((values.len() - 1) as f64 * p).round() as usize;
    values[index]
}

/// The second recognizer's thread: takes in, recovery times out.
fn second_recognizer(
    asked: mpsc::Receiver<(Instant, Vec<f32>)>,
    done: mpsc::SyncSender<Duration>,
) -> std::thread::JoinHandle<()> {
    let threads: i32 =
        std::env::var("JARVIS_TEST_SECOND_THREADS").map_or(3, |t| t.parse().unwrap());
    std::thread::spawn(move || {
        let before = rss_mb();
        let loading = Instant::now();
        let second = recognizer(threads);
        println!(
            "second recognizer, {threads} threads: loaded in {:.1} s, +{} MB resident",
            loading.elapsed().as_secs_f64(),
            rss_mb().saturating_sub(before)
        );
        for (at, take) in asked {
            for s in short_streams(&second, &take) {
                decode_all(&second, &s);
            }
            done.send(at.elapsed()).unwrap();
        }
    })
}

fn run(way: Way, speech: &[f32], takes: &[Vec<f32>]) -> Report {
    let main = recognizer(i32::from(TransducerSettings::NEMOTRON.threads));
    let stream = main.create_stream();
    let mut report = Report::default();
    let (ask, asked) = mpsc::sync_channel::<(Instant, Vec<f32>)>(4);
    let (done, recovered) = mpsc::sync_channel::<Duration>(4);
    let worker = (way == Way::Second).then(|| second_recognizer(asked, done));
    if way == Way::Second {
        // Let it load before the clock starts.
        std::thread::sleep(Duration::from_secs(25));
    }
    let every = EVERY.as_millis() as usize / 20;
    let first = FIRST.as_millis() as usize / 20;
    let mut pending: Option<Pending> = None;
    let mut next_take = 0;
    let started = Instant::now();
    for (i, frame) in speech.chunks(FRAME).enumerate() {
        let due = started + Duration::from_millis(20 * (i as u64 + 1));
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        let block = Instant::now();
        stream.accept_waveform(RATE, frame);
        let mut batched = false;
        while main.is_ready(&stream) {
            match pending.as_ref().and_then(|p| p.streams.first()) {
                Some(s) if way == Way::Batched && !batched && main.is_ready(s) => {
                    main.decode_multiple_streams(&[&stream, s]);
                    batched = true;
                }
                _ => main.decode(&stream),
            }
        }
        if main.is_endpoint(&stream) {
            main.reset(&stream);
        }
        if way != Way::None
            && i >= first
            && (i - first).is_multiple_of(every)
            && next_take < takes.len()
        {
            let take = &takes[next_take];
            next_take += 1;
            let asked_at = Instant::now();
            match way {
                Way::None => {}
                Way::Inline => {
                    for s in short_streams(&main, take) {
                        decode_all(&main, &s);
                    }
                    report.recoveries.push(asked_at.elapsed());
                }
                Way::Second => ask.send((asked_at, take.clone())).unwrap(),
                Way::Chunked | Way::Batched => {
                    pending = Some(Pending {
                        asked: asked_at,
                        streams: short_streams(&main, take),
                    });
                }
            }
        }
        if let Some(p) = &mut pending {
            // One chunk of the recovery per block.
            match p.streams.first() {
                Some(_) if batched => {}
                Some(s) if main.is_ready(s) => main.decode(s),
                Some(_) => {
                    p.streams.remove(0);
                }
                None => {}
            }
            if p.streams.is_empty() {
                report.recoveries.push(p.asked.elapsed());
                pending = None;
            }
        }
        while let Ok(took) = recovered.try_recv() {
            report.recoveries.push(took);
        }
        report.longest_block = report.longest_block.max(block.elapsed());
        report
            .lags
            .push(Instant::now().saturating_duration_since(due));
    }
    drop(ask);
    if let Some(worker) = worker {
        worker.join().unwrap();
    }
    while let Ok(took) = recovered.try_recv() {
        report.recoveries.push(took);
    }
    report
}

fn main() {
    let speech = audio::recording(&env("JARVIS_TEST_SPEECH"));
    let mut clips: Vec<PathBuf> = std::fs::read_dir(env("JARVIS_TEST_SHORT_WORDS"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| {
            p.extension().is_some_and(|e| e == "wav") && !p.to_string_lossy().contains("noise")
        })
        .collect();
    clips.sort();
    // The loud part with 100 ms each side is about what a take holds: the
    // clips are already cut close to the word.
    let takes: Vec<Vec<f32>> = clips
        .iter()
        .step_by(11)
        .map(|p| audio::recording(p))
        .collect();
    let only = std::env::var("JARVIS_TEST_WAY").unwrap_or_default();
    for way in [
        Way::None,
        Way::Inline,
        Way::Chunked,
        Way::Batched,
        Way::Second,
    ] {
        if !only.is_empty() && !format!("{way:?}").eq_ignore_ascii_case(&only) {
            continue;
        }
        let mut report = run(way, &speech, &takes);
        let n = report.recoveries.len();
        println!(
            "{way:?}: {n} recoveries, median {:.2} s, worst {:.2} s; listening lag median {:.0} ms, p99 {:.0} ms, worst {:.2} s; longest block {:.2} s",
            percentile(&mut report.recoveries, 0.5).as_secs_f64(),
            percentile(&mut report.recoveries, 1.0).as_secs_f64(),
            percentile(&mut report.lags, 0.5).as_secs_f64() * 1e3,
            percentile(&mut report.lags, 0.99).as_secs_f64() * 1e3,
            percentile(&mut report.lags, 1.0).as_secs_f64(),
            report.longest_block.as_secs_f64(),
        );
    }
}
