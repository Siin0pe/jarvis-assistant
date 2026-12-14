//! A fake voice engine and a fake audio output for the speech queue's tests:
//! CI machines have no sound device. Both write what happens to one shared
//! log, with the voice events, so a test checks their exact order.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use jarvis_voice::{
    AudioOutput, OutputError, Speaker, SpeakerSettings, Speech, TtsEngine, TtsError,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

/// How long a test waits for something that must happen.
pub(crate) const PATIENCE: Duration = Duration::from_secs(5);

/// Speech stops within this delay of `tts.stop()` (§6.1).
pub(crate) const STOP_BUDGET: Duration = Duration::from_millis(100);

pub(crate) const FIRST: &str = "Voici la première phrase de la réponse.";
pub(crate) const SECOND: &str = "Et voici la deuxième, juste après.";

/// Samples per second of the fake voice: one sample per character, so a
/// sentence of 20 characters lasts 20 ms.
const RATE: u32 = 1_000;

/// What happened, in order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Entry {
    /// The engine synthesized this text.
    Synthesized(String),
    /// The output started playing this text (decoded from its samples).
    Played(String),
    /// A voice event.
    Event(VoiceEvent),
}

/// The shared log, and a channel that wakes a test at each entry.
#[derive(Clone)]
pub(crate) struct Log {
    entries: Arc<Mutex<Vec<Entry>>>,
    /// When each `play` returned: the output handed over its last sample.
    play_ends: Arc<Mutex<Vec<Instant>>>,
    wake: Sender<()>,
}

impl Log {
    pub(crate) fn new() -> (Self, Receiver<()>) {
        let (wake, woken) = mpsc::channel();
        let log = Self {
            entries: Arc::new(Mutex::new(Vec::new())),
            play_ends: Arc::new(Mutex::new(Vec::new())),
            wake,
        };
        (log, woken)
    }

    pub(crate) fn push(&self, entry: Entry) {
        self.entries.lock().push(entry);
        self.wake();
    }

    fn wake(&self) {
        if self.wake.send(()).is_err() {
            // The test has its answer already and dropped its receiver.
        }
    }

    /// Pushes `entry` unless `stop` is cancelled, checked under the lock.
    /// Returns whether it was pushed.
    pub(crate) fn push_unless_stopped(&self, entry: Entry, stop: &CancellationToken) -> bool {
        {
            let mut entries = self.entries.lock();
            if stop.is_cancelled() {
                return false;
            }
            entries.push(entry);
        }
        self.wake();
        true
    }

    pub(crate) fn entries(&self) -> Vec<Entry> {
        self.entries.lock().clone()
    }

    /// When each `play` returned, in order.
    pub(crate) fn play_ends(&self) -> Vec<Instant> {
        self.play_ends.lock().clone()
    }
}

/// Encodes text as samples, one per character, so the output can tell
/// which sentence it plays.
fn encode(text: &str) -> Vec<f32> {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a char is at most 0x10FFFF, below f32's 2^24 exact integers"
    )]
    text.chars().map(|c| u32::from(c) as f32).collect()
}

fn decode(samples: &[f32]) -> String {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the samples come from `encode`"
    )]
    samples
        .iter()
        .filter_map(|&sample| char::from_u32(sample as u32))
        .collect()
}

/// A fake engine. A sentence containing `fail` fails; one containing
/// `silent` gives no sample.
pub(crate) struct FakeEngine {
    pub(crate) log: Log,
    /// Called after each synthesis, before it returns: a test holds the
    /// engine there to order the threads.
    pub(crate) after: Box<dyn FnMut(&str) + Send>,
}

impl TtsEngine for FakeEngine {
    fn synthesize(&mut self, text: &str, _lang: Lang) -> Result<Speech, TtsError> {
        if text.contains("fail") {
            return Err(TtsError::Synthesis("the fake engine fails".to_owned()));
        }
        self.log.push(Entry::Synthesized(text.to_owned()));
        (self.after)(text);
        let samples = if text.contains("silent") {
            Vec::new()
        } else {
            encode(text)
        };
        Ok(Speech {
            samples,
            sample_rate: RATE,
        })
    }
}

/// A fake output: unless stopped already, it logs the sentence it starts,
/// then plays it in real time by blocks of 10 ms, checking the stop signal
/// before each.
pub(crate) struct FakeOutput {
    pub(crate) log: Log,
    /// Called once the sentence is logged, before it plays.
    pub(crate) before: Box<dyn FnMut(&str) + Send>,
}

impl AudioOutput for FakeOutput {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        let text = decode(&speech.samples);
        // Checked under the log's lock: an entry pushed after a test read the
        // log once `stop` returned would be a sound heard after the stop.
        if !self
            .log
            .push_unless_stopped(Entry::Played(text.clone()), stop)
        {
            return Ok(());
        }
        (self.before)(&text);
        let start = Instant::now();
        let block = (speech.sample_rate / 100).max(1) as usize;
        let mut played = 0_usize;
        for chunk in speech.samples.chunks(block) {
            if stop.is_cancelled() {
                break;
            }
            // Each block has its deadline from the sentence's start, as on a
            // sound card: a late wake-up does not add to the next one.
            played += chunk.len();
            #[expect(clippy::cast_precision_loss, reason = "a test sentence is short")]
            let seconds = played as f64 / f64::from(speech.sample_rate);
            let deadline = start + Duration::from_secs_f64(seconds);
            std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        }
        self.log.play_ends.lock().push(Instant::now());
        Ok(())
    }
}

/// A speaker with the fakes, no hook, and the given threshold.
pub(crate) fn speaker(min_sentence_chars: usize) -> (Speaker, Log, Receiver<()>) {
    speaker_with(min_sentence_chars, Box::new(|_| {}), Box::new(|_| {}))
}

/// A speaker with the fakes and hooks on the engine and the output.
#[expect(clippy::expect_used, reason = "test helper")]
pub(crate) fn speaker_with(
    min_sentence_chars: usize,
    after_synthesis: Box<dyn FnMut(&str) + Send>,
    before_play: Box<dyn FnMut(&str) + Send>,
) -> (Speaker, Log, Receiver<()>) {
    let (log, woken) = Log::new();
    let events = log.clone();
    let speaker = Speaker::start(
        Box::new(FakeEngine {
            log: log.clone(),
            after: after_synthesis,
        }),
        Box::new(FakeOutput {
            log: log.clone(),
            before: before_play,
        }),
        &SpeakerSettings { min_sentence_chars },
        std::sync::Arc::new(jarvis_voice::clock::SystemClock::start()),
        move |event| events.push(Entry::Event(event)),
    )
    .expect("the speaker starts");
    (speaker, log, woken)
}

/// Waits until the log holds `entry`, then returns the whole log.
pub(crate) fn wait_for(log: &Log, woken: &Receiver<()>, entry: &Entry) -> Vec<Entry> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let entries = log.entries();
        if entries.contains(entry) {
            return entries;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(
            !left.is_zero() && woken.recv_timeout(left).is_ok(),
            "{entry:?} never came; the log: {entries:#?}"
        );
    }
}

pub(crate) fn turn(id: &str) -> TurnId {
    TurnId::new(id)
}

pub(crate) fn started(id: &str) -> Entry {
    Entry::Event(VoiceEvent::TtsStarted { turn_id: turn(id) })
}

pub(crate) fn sentence(id: &str, index: u32) -> Entry {
    Entry::Event(VoiceEvent::TtsSentence {
        turn_id: turn(id),
        index,
    })
}

pub(crate) fn ended(id: &str) -> Entry {
    Entry::Event(VoiceEvent::TtsEnded { turn_id: turn(id) })
}

pub(crate) fn synthesized(text: &str) -> Entry {
    Entry::Synthesized(text.to_owned())
}

pub(crate) fn played(text: &str) -> Entry {
    Entry::Played(text.to_owned())
}

/// The log without the syntheses and the sentences' events: what is heard,
/// and the turns' starts and ends.
pub(crate) fn heard(entries: &[Entry]) -> Vec<Entry> {
    entries
        .iter()
        .filter(|entry| {
            !matches!(
                entry,
                Entry::Synthesized(_) | Entry::Event(VoiceEvent::TtsSentence { .. })
            )
        })
        .cloned()
        .collect()
}
