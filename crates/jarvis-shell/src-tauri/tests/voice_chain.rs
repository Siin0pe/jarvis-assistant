//! The recette of the whole voice chain on files (JAR-139): Jarvis
//! assembled by the shell, on the real models (echo cancellation, Silero
//! VAD v6, openWakeWord's « Jarvis », the call rule, Nemotron and its
//! endpointer, the orchestrator, the voice), with a fake llama-server that
//! answers a fixed text. A [`Room`] plays synthetic clips into a fake
//! microphone at a sound card's pace and renders the voice in real time,
//! its echo sent back into the microphone.
//!
//! Ignored: they need the models (see `tests/support/chain.rs`), and run by
//! name, one at a time (nextest's `voice-chain` test group):
//!
//! ```text
//! JARVIS_TEST_MODELS=… ORT_DYLIB_PATH=… JARVIS_TEST_VOICE_CLIPS=… \
//! JARVIS_TEST_VOICE_OUT=<report folder> \
//! cargo nextest run -p jarvis-shell --test voice_chain --run-ignored only <test>
//! ```
//!
//! `JARVIS_TEST_VOICE_FR_ID` (optional) picks a French voice of
//! `models.lock`, on a machine too slow for the default one (JAR-165).
//!
//! The delays are measured on the room's clocks: the end of a clip is its
//! last sample captured, a first sound and a cut are the loudspeaker's
//! periods. Nothing is judged against the spec's numbers: the reference
//! machine gives estimates (AGENTS.md).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    reason = "test code: a failed unwrap is a failed test, and the measures are printed"
)]

#[path = "support/chain.rs"]
mod chain;
#[path = "support/fake_llama.rs"]
mod fake_llama;
#[path = "support/port.rs"]
mod port;
#[path = "support/room.rs"]
mod room;
#[path = "support/shell.rs"]
mod shell;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use chain::{Chain, Clip, answer, clips, path_from, seconds, start};
use jarvis_bench::metrics::normalize::normalize;
use jarvis_bench::metrics::wer::word_errors;
use jarvis_protocol::{Command, Event, Lang, ListenState, UserInput, WakeSource};
use room::Heard;
use serde_json::{Value, json};

/// How long Jarvis may take to wake after the end of a clip.
const WAKE_PATIENCE: Duration = Duration::from_secs(3);
/// How long the final text may take after the end of a clip: Nemotron
/// decodes in 1.12 s chunks at a real-time factor up to 1.8 here.
const FINAL_PATIENCE: Duration = Duration::from_secs(10);
/// How long the first sound may take after the turn started.
const SOUND_PATIENCE: Duration = Duration::from_secs(20);
/// « Stop » is said this long into the answer.
const STOP_INTO_ANSWER: Duration = Duration::from_millis(3_000);
/// How long a stop or an answer can take to end: the fake model's answer
/// sounds for about 8 s.
const STOP_PATIENCE: Duration = Duration::from_secs(10);
/// How long a misheard « stop » takes to start a turn: the end of its
/// utterance (800 ms of silence, `EndpointSettings`) and the transcript.
const MISHEARD_PATIENCE: Duration = Duration::from_secs(3);

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the voice models: see tests/support/chain.rs"]
async fn a_request_its_follow_up_and_a_stop_go_through_the_real_chain() {
    let clips = clips(&path_from("JARVIS_TEST_VOICE_CLIPS"));
    // The last clip of a kind: « Stop, arrête. » rather than a lone
    // « Stop. », which Pocket TTS says too short (AGENTS.md, JAR-89).
    let pick = |kind: &str| {
        clips
            .iter()
            .rfind(|clip| clip.entry.lang == Lang::Fr && clip.entry.kind == kind)
            .unwrap_or_else(|| panic!("a French {kind} clip"))
    };
    let chain = start(answer).await;
    println!("start: {:.2} s", chain.start_seconds);

    // « Jarvis, quelle heure est-il ? »: woken, heard, answered whole.
    // A take the wake word model hears offline (`clips.py` picks it): the
    // chain is under test here, not the wake word's recall.
    let first = clips
        .iter()
        .find(|clip| clip.entry.kind == "scenario")
        .expect("« Jarvis, quelle heure est-il ? »");
    let request = run_request(&chain, first, None).await;
    println!("request: {request:#}");
    record(&chain, "scenario-request");
    assert_eq!(request["woke"], true, "{request:#}");
    let text = request["transcript"]
        .as_str()
        .expect("the request was heard");
    assert!(text.to_lowercase().contains("heure"), "{text}");
    let spoken = chain
        .bus
        .wait(Instant::now(), Duration::from_secs(60), |event| {
            matches!(event, Event::SpeechState { speaking: false }).then_some(())
        })
        .await;
    assert!(spoken.is_some(), "the answer never ended");
    tokio::time::sleep(Duration::from_millis(500)).await;

    // The follow-up, without the wake word, then « stop » while it sounds.
    let follow_up = run_request(&chain, pick("follow-up"), Some(pick("stop"))).await;
    println!("follow-up: {follow_up:#}");
    record(&chain, "scenario-follow-up");
    let text = follow_up["transcript"]
        .as_str()
        .expect("the follow-up was heard without the wake word");
    assert!(text.to_lowercase().contains("temps"), "{text}");
    // The fake model ends the turn long before its answer has sounded, so
    // « stop » cuts the voice, not a turn: the cut is what counts.
    assert!(
        follow_up["stop"]["cutSeconds"].is_number(),
        "the voice was not cut: {follow_up:#}"
    );

    if let Some(out) = std::env::var_os("JARVIS_TEST_VOICE_OUT").map(PathBuf::from) {
        std::fs::create_dir_all(&out).unwrap();
        let report = json!({
            "startSeconds": chain.start_seconds,
            "request": request,
            "followUp": follow_up,
        });
        write_json(&out.join("scenario.json"), &report);
    }
    record(&chain, "scenario");
    chain.jarvis.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the voice models and a synthetic corpus: see tests/support/chain.rs"]
async fn a_synthetic_corpus_goes_through_the_real_chain() {
    let clips = clips(&path_from("JARVIS_TEST_VOICE_CLIPS"));
    let out = path_from("JARVIS_TEST_VOICE_OUT");
    std::fs::create_dir_all(&out).unwrap();
    let chain = start(answer).await;
    chain.room.stop_recording();
    let mut results = Vec::new();
    for clip in clips.iter().filter(|clip| clip.entry.kind == "request") {
        let stop = clips
            .iter()
            .rfind(|other| other.entry.kind == "stop" && other.entry.lang == clip.entry.lang);
        let result = run_request(&chain, clip, stop).await;
        println!("{result}");
        results.push(result);
        // Back to rest, so the next request has to wake Jarvis.
        if let Err(error) = chain
            .jarvis
            .orchestrator()
            .try_handle(Command::ListenStop)
            .await
        {
            println!("listen.stop: {error:?}");
        }
        settle(&chain).await;
    }
    write_json(
        &out.join("corpus.json"),
        &json!({ "startSeconds": chain.start_seconds, "requests": results }),
    );
    chain.jarvis.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the voice models and 30 min of background speech: see tests/support/chain.rs"]
async fn background_speech_without_the_wake_word_counts_false_wakes() {
    let background = jarvis_bench::wav::read(&path_from("JARVIS_TEST_VOICE_BACKGROUND")).unwrap();
    let out = path_from("JARVIS_TEST_VOICE_OUT");
    std::fs::create_dir_all(&out).unwrap();
    let chain = start(answer).await;
    chain.room.stop_recording();
    let started = Instant::now();
    let heard = chain.room.say(background).await;
    let events = chain.bus.since(started);
    let wakes: Vec<f64> = events
        .iter()
        .filter(|(_, event)| {
            // Every wake, also one in a conversation already listening,
            // which changes no state (JAR-183).
            matches!(
                event,
                Event::ListenWoke {
                    source: WakeSource::WakeWord
                }
            )
        })
        .map(|(at, _)| seconds(heard.start, *at))
        .collect();
    let turns = events
        .iter()
        .filter(|(_, event)| matches!(event, Event::TurnStarted { .. }))
        .count();
    let hours = seconds(heard.start, heard.end) / 3_600.0;
    let report = json!({
        "hours": hours,
        "falseWakes": wakes.len(),
        "falseWakesPerHour": f64::from(u32::try_from(wakes.len()).unwrap()) / hours,
        "wakeSeconds": wakes,
        "turnsStarted": turns,
    });
    println!("{report:#}");
    write_json(&out.join("background.json"), &report);
    chain.jarvis.stop().await;
}

/// Says `clip`, then `stop` once the answer sounds, and measures each step
/// from the end of the clip.
async fn run_request(chain: &Chain, clip: &Clip, stop: Option<&Clip>) -> Value {
    let heard = chain.room.say(clip.samples.clone()).await;
    let woke = chain
        .bus
        .wait(
            heard.start,
            heard.end - heard.start + WAKE_PATIENCE,
            |event| {
                matches!(
                    event,
                    Event::ListenState {
                        state: ListenState::Active
                    }
                )
                .then_some(())
            },
        )
        .await;
    let started = chain
        .bus
        .wait(
            heard.start,
            heard.end - heard.start + FINAL_PATIENCE,
            |event| match event {
                Event::TurnStarted {
                    input: UserInput::Voice { text, lang },
                } => Some((text.clone(), *lang)),
                _ => None,
            },
        )
        .await;
    let mut result = json!({
        "file": clip.entry.file,
        "lang": clip.entry.lang,
        "reference": clip.entry.text,
        "clipSeconds": clip.entry.seconds,
        "woke": woke.is_some(),
        "wakeSeconds": woke.map(|(at, ())| seconds(heard.end, at)),
    });
    let Some((started_at, (transcript, lang))) = started else {
        return result;
    };
    // The call rule hands the core the request without the name.
    let reference = clip
        .entry
        .text
        .strip_prefix("Jarvis")
        .map_or(clip.entry.text.as_str(), |rest| {
            rest.trim_start_matches(|c: char| c.is_ascii_punctuation() || c.is_whitespace())
        });
    let wer = word_errors(
        &normalize(reference, clip.entry.lang.into()),
        &normalize(&transcript, clip.entry.lang.into()),
    );
    result["transcript"] = json!(transcript);
    result["transcriptLang"] = json!(lang);
    result["finalSeconds"] = json!(seconds(heard.end, started_at));
    result["referenceWords"] = json!(wer.reference_words);
    result["wordErrors"] = json!(wer.errors());
    let first_sound = chain.room.first_sound(started_at, SOUND_PATIENCE).await;
    result["firstSoundSeconds"] = json!(first_sound.map(|at| seconds(heard.end, at)));
    if let (Some(stop), Some(sounding)) = (stop, first_sound) {
        tokio::time::sleep_until((sounding + STOP_INTO_ANSWER).into()).await;
        result["stop"] = run_stop(chain, stop).await;
    }
    let ended = chain
        .bus
        .wait(started_at, Duration::from_secs(60), |event| match event {
            Event::TurnEnded { latency, .. } => Some(latency.first_word_ms),
            _ => None,
        })
        .await;
    result["firstWordMs"] = json!(ended.and_then(|(_, ms)| ms));
    result
}

/// Says « stop » and measures the cut of the voice and the end of the turn.
async fn run_stop(chain: &Chain, stop: &Clip) -> Value {
    let Heard { start, end } = chain.room.say(stop.samples.clone()).await;
    // Cut or not, the answer ends: then the loudspeaker has noted a cut,
    // at its next period at most.
    let _silent = chain
        .bus
        .wait(start, STOP_PATIENCE, |event| {
            matches!(event, Event::SpeechState { speaking: false }).then_some(())
        })
        .await;
    let cut = chain.room.cut(start, Duration::from_millis(200)).await;
    // A « stop » heard as a request starts a turn once its utterance has
    // ended: the chain misheard it.
    let misheard = chain
        .bus
        .wait(start, MISHEARD_PATIENCE, |event| match event {
            Event::TurnStarted {
                input: UserInput::Voice { text, .. },
            } => Some(text.clone()),
            _ => None,
        })
        .await
        .map(|(_, text)| text);
    json!({
        "cutSeconds": cut.map(|at| seconds(end, at)),
        "misheardAs": misheard,
    })
}

/// Waits until Jarvis is silent and at rest.
async fn settle(chain: &Chain) {
    if let Some(since) = chain.bus.speaking_since() {
        let _silent = chain
            .bus
            .wait(since, STOP_PATIENCE, |event| {
                matches!(event, Event::SpeechState { speaking: false }).then_some(())
            })
            .await;
    }
    tokio::time::sleep(Duration::from_secs(1)).await;
}

/// Writes what the microphone and the loudspeaker recorded so far, to
/// listen to, when `JARVIS_TEST_VOICE_OUT` is set.
fn record(chain: &Chain, name: &str) {
    let Some(out) = std::env::var_os("JARVIS_TEST_VOICE_OUT").map(PathBuf::from) else {
        return;
    };
    std::fs::create_dir_all(&out).unwrap();
    let (microphone, loudspeaker) = chain.room.recordings();
    jarvis_bench::wav::write(&out.join(format!("{name}-microphone.wav")), &microphone).unwrap();
    jarvis_bench::wav::write(&out.join(format!("{name}-loudspeaker.wav")), &loudspeaker).unwrap();
}

fn write_json(path: &std::path::Path, value: &Value) {
    std::fs::write(path, serde_json::to_string_pretty(value).unwrap()).unwrap();
}
