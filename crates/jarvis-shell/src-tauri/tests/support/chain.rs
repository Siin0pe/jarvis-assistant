//! Jarvis assembled on the real voice models and a [`Room`], with a fake
//! llama-server, and a recorder of the bus (JAR-139).
//!
//! Set before running: `JARVIS_TEST_MODELS`, a models folder as
//! `jarvis-models fetch` fills it (Silero VAD v6, Nemotron, the voices of
//! `models.lock`, the wake word's three models); `ORT_DYLIB_PATH`, ONNX
//! Runtime 1.31 or later for the wake word (JAR-178); `JARVIS_TEST_VOICE_CLIPS`, the
//! clips of `scripts/voice-chain/clips.py`.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use jarvis_protocol::mock::MockModelStore;
use jarvis_protocol::{Event, EventEnvelope, Lang, ModelHealth, VoiceHealth};
use jarvis_shell_lib::{Jarvis, NoUpdater, PluginSources};
use jarvis_voice::SystemVoice;
use parking_lot::Mutex;
use serde::Deserialize;
use tokio::sync::Notify;

use crate::fake_llama::{Answer, FakeLlama};
use crate::room::Room;
use crate::shell::{Setup, setup};

/// A path from the environment variable `name`.
pub(crate) fn path_from(name: &str) -> PathBuf {
    std::env::var_os(name).map_or_else(
        || panic!("set {name}: see tests/support/chain.rs"),
        PathBuf::from,
    )
}

/// Jarvis on the room, started: the model and the voice are ready.
pub(crate) struct Chain {
    pub(crate) jarvis: Jarvis,
    pub(crate) room: Arc<Room>,
    pub(crate) bus: Recorder,
    /// From `start` to both ready.
    pub(crate) start_seconds: f64,
    _setup: Setup,
}

/// Assembles Jarvis on the real models of `JARVIS_TEST_MODELS`, the room's
/// devices and a fake model answering `answer`, then starts it. Panics when
/// the voice is not ready: the reason is the bug the recette looks for.
pub(crate) async fn start(answer: Answer) -> Chain {
    // The chain's logs, on the test's output (`RUST_LOG`, default `info`).
    if tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_unset| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_test_writer()
        .try_init()
        .is_err()
    {
        tracing::debug!("a logger was already set");
    }
    let setup = setup();
    let room = Room::new();
    let loudspeaker = Arc::clone(&room);
    let voice = SystemVoice::new(path_from("JARVIS_TEST_MODELS")).with_devices(
        room.microphone(),
        Arc::new(move || Ok(loudspeaker.loudspeaker())),
    );
    let jarvis = Jarvis::assemble(
        &setup.data,
        &setup.program,
        Arc::new(FakeLlama {
            answer: Some(answer),
            ..FakeLlama::default()
        }),
        Arc::new(voice),
        Arc::new(MockModelStore::installed()),
        // No plugin: the recette measures the voice.
        &PluginSources::none(),
        Arc::new(NoUpdater),
    )
    .expect("Jarvis assembles");
    let bus = Recorder::start(&jarvis);
    let started = Instant::now();
    jarvis.start().await.expect("the fake model starts");
    let health = bus
        .wait(started, Duration::from_secs(120), |event| match event {
            Event::VoiceHealth { health } => Some(health.clone()),
            _ => None,
        })
        .await
        .expect("no voice.health within 120 s");
    assert_eq!(health.1, VoiceHealth::Ready, "the voice did not start");
    bus.wait(started, Duration::from_secs(10), |event| {
        matches!(
            event,
            Event::ModelHealth {
                health: ModelHealth::Ready
            }
        )
        .then_some(())
    })
    .await
    .expect("the fake model is ready");
    let start_seconds = started.elapsed().as_secs_f64();
    // A second of the room's silence before anyone speaks: the speech
    // detector and the wake word read the audio before a word too.
    tokio::time::sleep(Duration::from_secs(1)).await;
    Chain {
        start_seconds,
        jarvis,
        room,
        bus,
        _setup: setup,
    }
}

/// Every event of the bus, with when it came.
#[derive(Clone)]
pub(crate) struct Recorder {
    log: Arc<Mutex<Vec<(Instant, EventEnvelope)>>>,
    changed: Arc<Notify>,
    /// Events the recorder missed: a measure taken after is wrong.
    missed: Arc<AtomicU64>,
}

impl Recorder {
    fn start(jarvis: &Jarvis) -> Self {
        let recorder = Self {
            log: Arc::default(),
            changed: Arc::new(Notify::new()),
            missed: Arc::default(),
        };
        let mut events = jarvis.bus().subscribe();
        let writer = recorder.clone();
        tokio::spawn(async move {
            loop {
                match events.recv().await {
                    Ok(envelope) => {
                        writer.log.lock().push((Instant::now(), envelope));
                        writer.changed.notify_waiters();
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(missed)) => {
                        // Panicking here would only end this task: the
                        // test's next read fails instead.
                        writer.missed.fetch_add(missed, Ordering::SeqCst);
                        writer.changed.notify_waiters();
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => return,
                }
            }
        });
        recorder
    }

    /// The first event at or after `after` that `wanted` picks, and when it
    /// came; `None` after `patience`.
    pub(crate) async fn wait<T>(
        &self,
        after: Instant,
        patience: Duration,
        mut wanted: impl FnMut(&Event) -> Option<T>,
    ) -> Option<(Instant, T)> {
        let deadline = tokio::time::Instant::now() + patience;
        loop {
            let changed = self.changed.notified();
            self.check();
            if let Some(found) = self
                .log
                .lock()
                .iter()
                .filter(|(at, _)| *at >= after)
                .find_map(|(at, envelope)| wanted(&envelope.event).map(|found| (*at, found)))
            {
                return Some(found);
            }
            if tokio::time::timeout_at(deadline, changed).await.is_err() {
                return None;
            }
        }
    }

    /// Fails the test once the recorder has missed an event.
    fn check(&self) {
        let missed = self.missed.load(Ordering::SeqCst);
        assert_eq!(missed, 0, "the recorder missed {missed} events");
    }

    /// When Jarvis started speaking, if he still speaks.
    pub(crate) fn speaking_since(&self) -> Option<Instant> {
        self.check();
        self.log
            .lock()
            .iter()
            .rev()
            .find_map(|(at, envelope)| match envelope.event {
                Event::SpeechState { speaking } => Some(speaking.then_some(*at)),
                _ => None,
            })
            .flatten()
    }

    /// The events since `after`.
    pub(crate) fn since(&self, after: Instant) -> Vec<(Instant, Event)> {
        self.check();
        self.log
            .lock()
            .iter()
            .filter(|(at, _)| *at >= after)
            .map(|(at, envelope)| (*at, envelope.event.clone()))
            .collect()
    }
}

/// One clip of `clips.jsonl`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClipEntry {
    pub(crate) file: String,
    pub(crate) lang: Lang,
    pub(crate) kind: String,
    pub(crate) text: String,
    pub(crate) seconds: f64,
}

/// A clip and its samples.
#[derive(Debug, Clone)]
pub(crate) struct Clip {
    pub(crate) entry: ClipEntry,
    pub(crate) samples: Vec<f32>,
}

/// The clips of `dir`, in the order of its `clips.jsonl`.
pub(crate) fn clips(dir: &Path) -> Vec<Clip> {
    std::fs::read_to_string(dir.join("clips.jsonl"))
        .expect("clips.jsonl")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            let entry: ClipEntry = serde_json::from_str(line).expect("a clip entry");
            let samples = jarvis_bench::wav::read(&dir.join(&entry.file)).expect("a 16 kHz clip");
            Clip { entry, samples }
        })
        .collect()
}

/// The fake model's answer: four sentences in the language the system
/// prompt asks for, long enough to be stopped while it sounds.
pub(crate) fn answer(request: &str) -> Vec<String> {
    let sentences: &[&str] = if request.contains("Answer in English") {
        &[
            "It is a quarter past ten. ",
            "The sun is shining over the city this morning. ",
            "I can also give you tomorrow's weather if you like. ",
            "Just tell me what you need.",
        ]
    } else {
        &[
            "Il est dix heures et quart. ",
            "Le soleil brille sur la ville ce matin. ",
            "Je peux aussi te donner la météo de demain si tu veux. ",
            "Dis-moi simplement ce dont tu as besoin.",
        ]
    };
    sentences.iter().map(|&s| s.to_owned()).collect()
}

/// Seconds from `from` to `to`, negative when `to` came first.
pub(crate) fn seconds(from: Instant, to: Instant) -> f64 {
    if to >= from {
        to.duration_since(from).as_secs_f64()
    } else {
        -from.duration_since(to).as_secs_f64()
    }
}
