//! The speaker with a voice that streams: a sentence plays from
//! its first part while the rest is computed, a stop cuts it and ends its
//! computation, and the output hears where each sentence ends.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use jarvis_voice::{
    AudioOutput, OutputError, Speaker, SpeakerSettings, Speech, TtsEngine, TtsError,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

/// How long a test waits for something that must happen.
const PATIENCE: Duration = Duration::from_secs(5);
/// Speech stops within this delay of `tts.stop()` (§6.1).
const STOP_BUDGET: Duration = Duration::from_millis(100);
/// The time the fake voice takes to compute a part, and the part's length
/// at its rate: Pocket TTS's 80 ms frames, computed in real time.
const PART: Duration = Duration::from_millis(80);
const RATE: u32 = 1_000;

#[derive(Debug, Clone, PartialEq)]
enum Entry {
    /// The voice computed this part of a sentence.
    Computed(String, usize),
    /// The output played it.
    Played(String, usize),
    /// The output heard the sentence's end; `true` when it was stopped.
    SentenceEnd {
        stopped: bool,
    },
    Event(VoiceEvent),
}

#[derive(Clone)]
struct Log {
    entries: Arc<Mutex<Vec<Entry>>>,
    wake: Sender<()>,
}

impl Log {
    fn push(&self, entry: Entry) {
        self.entries.lock().push(entry);
        if self.wake.send(()).is_err() {
            // The test has its answer and dropped its receiver.
        }
    }

    fn entries(&self) -> Vec<Entry> {
        self.entries.lock().clone()
    }
}

/// A voice that computes each word of a sentence as a part, `PART` apart.
/// Each part's samples encode its sentence's first word and its index.
struct StreamingVoice {
    log: Log,
    /// Parts computed, stops included.
    computed: Arc<AtomicUsize>,
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

impl TtsEngine for StreamingVoice {
    fn synthesize(&mut self, _text: &str, _lang: Lang) -> Result<Speech, TtsError> {
        unreachable!("the speaker asks for parts")
    }

    fn synthesize_parts(
        &mut self,
        text: &str,
        _lang: Lang,
        stop: &CancellationToken,
        part: &mut (dyn FnMut(Speech) -> bool + Send),
    ) -> Result<(), TtsError> {
        let sentence = words(text)[0].clone();
        for index in 0..words(text).len() {
            if stop.is_cancelled() {
                return Ok(());
            }
            std::thread::sleep(PART);
            self.computed.fetch_add(1, Ordering::SeqCst);
            self.log.push(Entry::Computed(sentence.clone(), index));
            #[expect(clippy::cast_precision_loss, reason = "a few parts")]
            let samples = vec![index as f32; 10];
            if !part(Speech {
                samples,
                sample_rate: RATE,
            }) {
                return Ok(());
            }
        }
        Ok(())
    }
}

/// An output that logs each part and each sentence's end, and plays a part
/// in real time, checking the stop every 10 ms.
struct PartsOutput {
    log: Log,
    /// The sentence each part belongs to, given by the test in order.
    sentence: Arc<Mutex<String>>,
}

impl AudioOutput for PartsOutput {
    fn play(&mut self, _speech: &Speech, _stop: &CancellationToken) -> Result<(), OutputError> {
        unreachable!("the speaker plays parts")
    }

    fn play_part(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the samples encode a small index"
        )]
        let index = speech.samples[0] as usize;
        self.log
            .push(Entry::Played(self.sentence.lock().clone(), index));
        for _ in 0..speech.samples.len() {
            if stop.is_cancelled() {
                break;
            }
            std::thread::sleep(Duration::from_millis(1_000 / u64::from(RATE)));
        }
        Ok(())
    }

    fn end_sentence(&mut self, stop: &CancellationToken) -> Result<(), OutputError> {
        self.log.push(Entry::SentenceEnd {
            stopped: stop.is_cancelled(),
        });
        Ok(())
    }
}

struct Setup {
    speaker: Speaker,
    log: Log,
    woken: Receiver<()>,
    computed: Arc<AtomicUsize>,
    sentence: Arc<Mutex<String>>,
}

#[expect(clippy::expect_used, reason = "test helper")]
fn setup() -> Setup {
    let (wake, woken) = mpsc::channel();
    let log = Log {
        entries: Arc::new(Mutex::new(Vec::new())),
        wake,
    };
    let computed = Arc::new(AtomicUsize::new(0));
    let sentence = Arc::new(Mutex::new(String::new()));
    let events = log.clone();
    let speaker = Speaker::start(
        Box::new(StreamingVoice {
            log: log.clone(),
            computed: Arc::clone(&computed),
        }),
        Box::new(PartsOutput {
            log: log.clone(),
            sentence: Arc::clone(&sentence),
        }),
        &SpeakerSettings::default(),
        Arc::new(jarvis_voice::clock::SystemClock::start()),
        move |event| events.push(Entry::Event(event)),
    )
    .expect("the speaker starts");
    Setup {
        speaker,
        log,
        woken,
        computed,
        sentence,
    }
}

fn wait_for(setup: &Setup, entry: &Entry) -> Vec<Entry> {
    let deadline = Instant::now() + PATIENCE;
    loop {
        let entries = setup.log.entries();
        if entries.contains(entry) {
            return entries;
        }
        let left = deadline.saturating_duration_since(Instant::now());
        assert!(
            !left.is_zero() && setup.woken.recv_timeout(left).is_ok(),
            "{entry:?} never came; the log: {entries:#?}"
        );
    }
}

fn turn() -> TurnId {
    TurnId::new("t1")
}

fn ended() -> Entry {
    Entry::Event(VoiceEvent::TtsEnded { turn_id: turn() })
}

fn position(entries: &[Entry], entry: &Entry) -> usize {
    entries
        .iter()
        .position(|e| e == entry)
        .unwrap_or_else(|| panic!("{entry:?} is not in {entries:#?}"))
}

#[test]
fn a_sentence_plays_from_its_first_part_while_the_rest_is_computed() {
    let setup = setup();
    *setup.sentence.lock() = "un".to_owned();
    setup
        .speaker
        .speak("un deux trois quatre".to_owned(), turn(), Lang::Fr)
        .unwrap();
    setup.speaker.end_turn(turn()).unwrap();
    let entries = wait_for(&setup, &ended());
    // Heard before the voice is done: the first part plays while the third
    // is computed.
    assert!(
        position(&entries, &Entry::Played("un".to_owned(), 0))
            < position(&entries, &Entry::Computed("un".to_owned(), 2)),
        "{entries:#?}"
    );
    // Every part in order, then the sentence's end, then `tts.ended`.
    let heard: Vec<_> = entries
        .iter()
        .filter(|e| !matches!(e, Entry::Computed(..)))
        .cloned()
        .collect();
    assert_eq!(
        heard,
        [
            Entry::Event(VoiceEvent::TtsStarted { turn_id: turn() }),
            Entry::Event(VoiceEvent::TtsSentence {
                turn_id: turn(),
                index: 0,
            }),
            Entry::Played("un".to_owned(), 0),
            Entry::Played("un".to_owned(), 1),
            Entry::Played("un".to_owned(), 2),
            Entry::Played("un".to_owned(), 3),
            Entry::SentenceEnd { stopped: false },
            ended(),
        ]
    );
}

#[test]
fn a_stop_cuts_a_sentence_in_parts_and_ends_its_computation() {
    let setup = setup();
    // 40 parts: 3.2 s of computation if nothing stops it.
    let long = vec!["mot"; 40].join(" ");
    setup.speaker.speak(long, turn(), Lang::Fr).unwrap();
    wait_for(&setup, &Entry::Played(String::new(), 1));
    let stopped_at = Instant::now();
    setup.speaker.stop();
    wait_for(&setup, &ended());
    assert!(
        stopped_at.elapsed() < STOP_BUDGET,
        "{:?}",
        stopped_at.elapsed()
    );
    // The output drops what it holds of the sentence.
    wait_for(&setup, &Entry::SentenceEnd { stopped: true });
    // The voice stops computing within a part of the stop.
    let computed = setup.computed.load(Ordering::SeqCst);
    std::thread::sleep(PART * 3);
    assert!(
        setup.computed.load(Ordering::SeqCst) <= computed + 1,
        "the voice went on computing"
    );
    assert!(computed < 10, "{computed} parts computed of 40");
    // Nothing of it is heard after the stop.
    let entries = setup.log.entries();
    let after = &entries[position(&entries, &ended())..];
    assert!(
        !after.iter().any(|e| matches!(e, Entry::Played(..))),
        "{entries:#?}"
    );
}

#[test]
fn each_sentence_is_announced_then_ends_before_the_next_one_plays() {
    let setup = setup();
    setup
        .speaker
        .speak("un deux".to_owned(), turn(), Lang::Fr)
        .unwrap();
    setup
        .speaker
        .speak("trois quatre".to_owned(), turn(), Lang::Fr)
        .unwrap();
    setup.speaker.end_turn(turn()).unwrap();
    let entries = wait_for(&setup, &ended());
    let shape: Vec<&str> = entries
        .iter()
        .filter_map(|e| match e {
            Entry::Event(VoiceEvent::TtsSentence { index: 0, .. }) => Some("first"),
            Entry::Event(VoiceEvent::TtsSentence { index: 1, .. }) => Some("second"),
            Entry::Played(..) => Some("part"),
            Entry::SentenceEnd { .. } => Some("end"),
            _ => None,
        })
        .collect();
    assert_eq!(
        shape,
        [
            "first", "part", "part", "end", "second", "part", "part", "end"
        ]
    );
}
