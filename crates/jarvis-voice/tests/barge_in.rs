//! The listening thread silences Jarvis itself at a barge-in (spec §6.1): the
//! core of these tests reads no event and sends no stop while the user
//! speaks. On fake parts.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use jarvis_protocol::{
    CoreSettings, Lang, ListenState, RecognitionModel, TurnId, VoiceEvent, VoiceHealth, VoiceInfo, VoiceLink,
    VoiceMode,
};
use jarvis_voice::{
    AudioOutput, ListeningParts, OutputError, ShortStep, Speech, SpeechParts, SttEngine, SttError,
    Transcript, VoiceParts, VoiceServiceClient, VoiceStartError,
};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

#[path = "support/service.rs"]
#[expect(
    dead_code,
    reason = "the fakes serve tests/service.rs too; this binary uses a part"
)]
mod fakes;

use fakes::{FakeParts, Start, next, say, utterance};

/// Speech stops within this delay of a barge-in (§6.1).
const STOP_BUDGET: Duration = Duration::from_millis(100);

/// When something first happened.
type Mark = Arc<Mutex<Option<Instant>>>;

fn mark(at: &Mark) {
    at.lock().get_or_insert_with(Instant::now);
}

/// The fake parts, which note when the recognizer first gave a text, so the
/// barge-in is judged, and when the output was cut.
struct Watched {
    parts: FakeParts,
    judged: Mark,
    cut: Mark,
}

impl VoiceParts for Watched {
    fn speech(&self, voices: &BTreeMap<Lang, String>) -> Result<SpeechParts, VoiceStartError> {
        let mut speech = self.parts.speech(voices)?;
        speech.output = Box::new(Output {
            output: speech.output,
            cut: Arc::clone(&self.cut),
        });
        Ok(speech)
    }

    fn listening(&self, recognition: RecognitionModel) -> Result<ListeningParts, VoiceStartError> {
        let mut listening = self.parts.listening(recognition)?;
        let judged = Arc::clone(&self.judged);
        listening.recognizer = listening.recognizer.map(|load| {
            Box::new(move || -> Result<Box<dyn SttEngine>, SttError> {
                let engine = load()?;
                Ok(Box::new(Engine { engine, judged }) as Box<dyn SttEngine>)
            }) as jarvis_voice::LoadRecognizer
        });
        Ok(listening)
    }

    fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceStartError> {
        self.parts.voices()
    }
}

struct Output {
    output: Box<dyn AudioOutput>,
    cut: Mark,
}

impl AudioOutput for Output {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        let played = self.output.play(speech, stop);
        if stop.is_cancelled() {
            mark(&self.cut);
        }
        played
    }
}

struct Engine {
    engine: Box<dyn SttEngine>,
    judged: Mark,
}

impl SttEngine for Engine {
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError> {
        let texts = self.engine.accept(samples)?;
        if !texts.is_empty() {
            mark(&self.judged);
        }
        Ok(texts)
    }

    fn finish(&mut self) -> Result<Vec<Transcript>, SttError> {
        self.engine.finish()
    }

    fn reset(&mut self) {
        self.engine.reset();
    }

    fn set_language(&mut self, lang: Lang) {
        self.engine.set_language(lang);
    }

    fn start_short(&mut self, take: &[f32], lang: Lang) {
        self.engine.start_short(take, lang);
    }

    fn step_short(&mut self) -> Result<ShortStep, SttError> {
        self.engine.step_short()
    }

    fn cancel_short(&mut self) {
        self.engine.cancel_short();
    }
}

/// How the listening opens.
enum Listening {
    /// With the voice.
    AtStart,
    /// Once its models are installed.
    Installed,
    /// With the voice, its recognizer loaded once installed.
    RecognizerInstalled,
}

/// The user speaks over a sentence of 10 s while the core reads nothing: the
/// voice is cut, then the core finds one `voice.bargein` and the end of the
/// voice, in that order.
async fn cut_without_the_core(listening: Listening) {
    let parts = FakeParts {
        heard: "attends",
        sentence: Duration::from_secs(10),
        ..FakeParts::new(Start::Works, Start::Works)
    };
    let missing = match listening {
        Listening::AtStart => None,
        Listening::Installed => Some(Arc::clone(&parts.models_missing)),
        Listening::RecognizerInstalled => Some(Arc::clone(&parts.no_recognizer)),
    };
    if let Some(missing) = &missing {
        missing.store(true, Ordering::SeqCst);
    }
    let sink = Arc::clone(&parts.microphone.sink);
    let (judged, cut) = (Mark::default(), Mark::default());
    let voice = VoiceServiceClient::new(Arc::new(Watched {
        parts,
        judged: Arc::clone(&judged),
        cut: Arc::clone(&cut),
    }));
    let mut events = voice.take_events().unwrap();
    // Push-to-talk, key up: only a barge-in can come of what is said.
    voice.set_mode(VoiceMode::Ptt).await.unwrap();
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health
    if let Some(missing) = missing {
        missing.store(false, Ordering::SeqCst);
        voice.listening_installed();
        assert_eq!(
            next(&mut events).await,
            VoiceEvent::Health {
                health: VoiceHealth::Ready
            }
        );
    }

    let turn = TurnId::new("t1");
    voice
        .speak("Il fera beau demain.".to_owned(), turn.clone(), Lang::Fr)
        .await
        .unwrap();
    voice.end_turn(turn.clone()).await;
    fakes::sounds(&mut events, &turn).await;

    say(&sink, &utterance(600, 300)).await;
    let cut_at = tokio::time::timeout(fakes::PATIENCE, async {
        loop {
            if let Some(at) = *cut.lock() {
                return at;
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the voice was not cut");
    let judged_at = judged.lock().expect("the recognizer heard nothing");
    let delay = cut_at.duration_since(judged_at);
    assert!(delay < STOP_BUDGET, "cut {delay:?} after the barge-in");

    let mut seen = Vec::new();
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_secs(1), events.recv()).await {
        seen.push(event);
    }
    assert_eq!(
        seen,
        [VoiceEvent::BargeIn, VoiceEvent::TtsEnded { turn_id: turn }]
    );
}

#[tokio::test]
async fn a_barge_in_cuts_the_voice_while_the_core_reads_nothing() {
    cut_without_the_core(Listening::AtStart).await;
}

#[tokio::test]
async fn listening_opened_after_the_start_cuts_the_voice_too() {
    cut_without_the_core(Listening::Installed).await;
}

#[tokio::test]
async fn a_recognizer_loaded_after_the_start_cuts_the_voice_too() {
    cut_without_the_core(Listening::RecognizerInstalled).await;
}

/// The core, late, still gives the cut turn a sentence: it is never heard,
/// so the user's words that are in it are not taken for its echo.
#[tokio::test]
async fn a_sentence_of_the_cut_turn_is_no_echo() {
    let parts = FakeParts {
        heard: "attends",
        sentence: Duration::from_secs(10),
        ..FakeParts::new(Start::Works, Start::Works)
    };
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.set_listen_state(ListenState::Active).await;
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health
    let turn = TurnId::new("t1");
    voice
        .speak("Il fera beau demain.".to_owned(), turn.clone(), Lang::Fr)
        .await
        .unwrap();
    fakes::sounds(&mut events, &turn).await;
    // The barge-in, then the request it opens.
    say(&sink, &utterance(600, 1_500)).await;
    while !matches!(next(&mut events).await, VoiceEvent::Final { .. }) {}

    voice
        .speak("Attends encore un peu.".to_owned(), turn.clone(), Lang::Fr)
        .await
        .unwrap();
    voice.end_turn(turn).await;
    say(&sink, &utterance(400, 1_500)).await;

    // `next` fails when no request comes.
    while !matches!(next(&mut events).await, VoiceEvent::Final { .. }) {}
}
