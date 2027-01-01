use std::sync::Arc;
use std::sync::mpsc;

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use super::Speaker;
use crate::tts::ports::{AudioOutput, Speech, TtsEngine};
use crate::{OutputError, TtsError};

struct Silent;

impl TtsEngine for Silent {
    fn synthesize(&mut self, _text: &str, _lang: Lang) -> Result<Speech, TtsError> {
        Ok(Speech {
            samples: Vec::new(),
            sample_rate: 16_000,
        })
    }
}

impl AudioOutput for Silent {
    fn play(&mut self, _speech: &Speech, _stop: &CancellationToken) -> Result<(), OutputError> {
        Ok(())
    }
}

/// Records every sentence synthesized, returning one sample so playback runs.
struct RecordingTts(Arc<Mutex<Vec<String>>>);

impl TtsEngine for RecordingTts {
    fn synthesize(&mut self, text: &str, _lang: Lang) -> Result<Speech, TtsError> {
        self.0.lock().push(text.to_owned());
        Ok(Speech {
            samples: vec![0.1],
            sample_rate: 16_000,
        })
    }
}

/// Blocks playback on the first sentence until `release` fires, so a test can
/// cancel a queued wait announcement before playback reaches it.
struct GatedOutput {
    entered: Mutex<Option<mpsc::Sender<()>>>,
    release: Mutex<Option<mpsc::Receiver<()>>>,
    played: Arc<Mutex<u32>>,
}

impl AudioOutput for GatedOutput {
    fn play(&mut self, _speech: &Speech, _stop: &CancellationToken) -> Result<(), OutputError> {
        if let Some(entered) = self.entered.lock().take() {
            let _sent = entered.send(());
        }
        if let Some(release) = self.release.lock().take() {
            let _released = release.recv();
        }
        *self.played.lock() += 1;
        Ok(())
    }
}

/// A turn's token is forgotten at its end, stopped or not: a session of
/// many turns keeps none.
#[test]
fn a_turn_is_forgotten_at_its_end() {
    let speaker = Speaker::start(
        Box::new(Silent),
        Box::new(Silent),
        Arc::new(crate::clock::SystemClock::start()),
        |_| {},
    )
    .unwrap();
    for turn in ["a", "b"] {
        speaker
            .speak("Une phrase.".to_owned(), TurnId::new(turn), Lang::Fr)
            .unwrap();
    }
    speaker.stop();
    assert_eq!(speaker.queue.lock().turns.len(), 2);
    speaker.end_turn(TurnId::new("a")).unwrap();
    speaker.end_turn(TurnId::new("b")).unwrap();
    assert!(speaker.queue.lock().turns.is_empty());
}

/// A turn silenced by `stop_turn` before any sentence reached the speaker is
/// kept until `end_turn` and then forgotten cleanly (ADR-0241).
#[test]
fn stop_turn_is_forgotten_at_end_turn() {
    let speaker = Speaker::start(
        Box::new(Silent),
        Box::new(Silent),
        Arc::new(crate::clock::SystemClock::start()),
        |_| {},
    )
    .unwrap();
    let turn = TurnId::new("early");
    speaker.stop_turn(turn.clone());
    assert_eq!(speaker.queue.lock().turns.len(), 1);
    speaker
        .speak("En retard.".to_owned(), turn.clone(), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn).unwrap();
    assert_eq!(speaker.queue.lock().turns.len(), 0);
}

/// A wait announcement whose token is cancelled before playback reaches it is
/// dropped (neither played nor emitted as `tts.sentence`), while the following
/// answer plays normally (ADR-0241).
#[test]
fn a_stale_announcement_is_dropped_before_playback_starts() {
    let synthesized = Arc::new(Mutex::new(Vec::new()));
    let played = Arc::new(Mutex::new(0_u32));
    let events = Arc::new(Mutex::new(Vec::new()));
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let (ended_tx, ended_rx) = mpsc::channel();
    let speaker = Speaker::start(
        Box::new(RecordingTts(Arc::clone(&synthesized))),
        Box::new(GatedOutput {
            entered: Mutex::new(Some(entered_tx)),
            release: Mutex::new(Some(release_rx)),
            played: Arc::clone(&played),
        }),
        Arc::new(crate::clock::SystemClock::start()),
        {
            let events = Arc::clone(&events);
            move |event| {
                let is_end = matches!(event, VoiceEvent::TtsEnded { .. });
                events.lock().push(event);
                if is_end {
                    let _sent = ended_tx.send(());
                }
            }
        },
    )
    .unwrap();

    let turn = TurnId::new("t1");
    // Sentence 0 occupies playback so sentence 1 sits queued behind it.
    speaker
        .speak("Première phrase.".to_owned(), turn.clone(), Lang::Fr)
        .unwrap();
    entered_rx.recv().unwrap();

    let still_relevant = CancellationToken::new();
    speaker
        .speak_while(
            "Je regarde ton écran.".to_owned(),
            turn.clone(),
            Lang::Fr,
            still_relevant.clone(),
        )
        .unwrap();
    // The step finishes before playback can read the announcement.
    still_relevant.cancel();
    speaker
        .speak("Voici la réponse.".to_owned(), turn.clone(), Lang::Fr)
        .unwrap();
    speaker.end_turn(turn).unwrap();

    release_tx.send(()).unwrap();
    ended_rx.recv().unwrap();
    speaker.shutdown();

    // Only sentences 0 and 2 played; sentence 1 (index 1) was dropped.
    assert_eq!(*played.lock(), 2);
    let indices: Vec<u32> = events
        .lock()
        .iter()
        .filter_map(|event| match event {
            VoiceEvent::TtsSentence { index, .. } => Some(*index),
            _ => None,
        })
        .collect();
    assert_eq!(indices, [0, 2]);
}

/// Once a wait announcement has already started playing, cancelling its
/// relevance token lets it finish cleanly without cutting it mid-word.
#[test]
fn an_announcement_already_playing_is_not_cut_by_its_relevance_token() {
    let synthesized = Arc::new(Mutex::new(Vec::new()));
    let played = Arc::new(Mutex::new(0_u32));
    let (entered_tx, entered_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let speaker = Speaker::start(
        Box::new(RecordingTts(Arc::clone(&synthesized))),
        Box::new(GatedOutput {
            entered: Mutex::new(Some(entered_tx)),
            release: Mutex::new(Some(release_rx)),
            played: Arc::clone(&played),
        }),
        Arc::new(crate::clock::SystemClock::start()),
        |_| {},
    )
    .unwrap();

    let turn = TurnId::new("t2");
    let still_relevant = CancellationToken::new();
    speaker
        .speak_while(
            "Je regarde ton écran.".to_owned(),
            turn.clone(),
            Lang::Fr,
            still_relevant.clone(),
        )
        .unwrap();
    // Playback has already started sentence 0.
    entered_rx.recv().unwrap();
    still_relevant.cancel();
    release_tx.send(()).unwrap();
    speaker.end_turn(turn).unwrap();
    speaker.shutdown();

    assert_eq!(*played.lock(), 1);
}

/// Writes each end of a speech, beside the events.
struct Finishing(Arc<Mutex<Vec<String>>>);

impl AudioOutput for Finishing {
    fn play(&mut self, _speech: &Speech, _stop: &CancellationToken) -> Result<(), OutputError> {
        Ok(())
    }

    fn finish(&mut self, _stop: &CancellationToken) -> Result<(), OutputError> {
        self.0.lock().push("finished".to_owned());
        Ok(())
    }
}

/// The output holds up to 100 ms of his voice after a sentence: the end is
/// told after it, as a lone « oui » accepts a card from then on.
#[test]
fn the_end_of_a_speech_comes_after_its_last_sound() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let events = Arc::clone(&seen);
    let (ended_tx, ended_rx) = mpsc::channel();
    let speaker = Speaker::start(
        Box::new(RecordingTts(Arc::default())),
        Box::new(Finishing(Arc::clone(&seen))),
        Arc::new(crate::clock::SystemClock::start()),
        move |event| {
            let name = match event {
                VoiceEvent::TtsEnded { .. } => "ended",
                VoiceEvent::TtsSilent { .. } => "silent",
                _ => return,
            };
            events.lock().push(name.to_owned());
            if name == "silent" {
                let _sent = ended_tx.send(());
            }
        },
    )
    .unwrap();
    speaker
        .speak("Une phrase.".to_owned(), TurnId::new("t"), Lang::Fr)
        .unwrap();
    // Its question makes no sound.
    speaker.end_turn(TurnId::new("q")).unwrap();
    ended_rx.recv().unwrap();
    speaker.shutdown();
    assert_eq!(*seen.lock(), ["finished", "ended", "silent"]);
}
