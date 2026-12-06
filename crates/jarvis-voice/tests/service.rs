//! The voice service behind `VoiceLink` (JAR-110, JAR-111), on fake parts:
//! CI machines have no sound device. A voice that fails to start says so in
//! `voice.health` and refuses to speak; one that starts speaks a turn and
//! ends it; an utterance heard while the conversation is active reaches the
//! recognizer and the core; a voice over Jarvis cuts him, his own echo does
//! not; the wake word wakes him at rest.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use jarvis_protocol::{
    AudioDevice, CoreSettings, Lang, ListenState, TurnId, VoiceError, VoiceEvent, VoiceHealth,
    VoiceLink, VoiceMode,
};
use jarvis_voice::{
    AudioBackend, AudioHistory, AudioOutput, CaptureError, FRAME_SAMPLES, Frame, InputDevice,
    ListeningParts, OutputError, SampleSink, SharedSensitivity, Speech, SpeechEvent, SpeechParts,
    StreamFormat, SttEngine, SttError, Transcript, TtsEngine, TtsError, Vad, VoiceParts,
    VoiceServiceClient, VoiceStartError, WakeError, WakeWord,
};
use parking_lot::Mutex;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_util::sync::CancellationToken;

const PATIENCE: Duration = Duration::from_secs(5);

/// What the fake parts give at start.
#[derive(Clone, Copy)]
enum Start {
    Works,
    Fails,
    NoMicrophone,
}

struct FakeParts {
    speech: Start,
    listening: Start,
    microphone: Arc<FakeAudio>,
    /// What the recognizer hears in any utterance.
    heard: &'static str,
    /// Samples the recognizer was given.
    fed: Arc<AtomicUsize>,
    /// How long each sentence plays.
    sentence: Duration,
}

impl FakeParts {
    fn new(speech: Start, listening: Start) -> Self {
        Self {
            speech,
            listening,
            microphone: Arc::new(FakeAudio::default()),
            heard: "bonjour",
            fed: Arc::default(),
            sentence: Duration::from_millis(10),
        }
    }
}

impl VoiceParts for FakeParts {
    fn speech(&self, _voices: &BTreeMap<Lang, String>) -> Result<SpeechParts, VoiceStartError> {
        match self.speech {
            Start::Fails => Err(VoiceStartError::NoVoice(
                "the fake voice is not installed".to_owned(),
            )),
            _ => Ok(SpeechParts {
                engine: Box::new(FakeEngine(self.sentence)),
                output: Box::new(FakeOutput),
                switch: None,
            }),
        }
    }

    fn listening(
        &self,
        _sensitivity: SharedSensitivity,
    ) -> Result<ListeningParts, VoiceStartError> {
        if matches!(self.listening, Start::Fails) {
            return Err(VoiceStartError::Manifest("the fake detector".to_owned()));
        }
        self.microphone.plugged.store(
            !matches!(self.listening, Start::NoMicrophone),
            Ordering::SeqCst,
        );
        let recognizer = FakeRecognizer {
            text: self.heard,
            fed: Arc::clone(&self.fed),
            said: false,
        };
        Ok(ListeningParts {
            audio: Arc::clone(&self.microphone) as Arc<dyn AudioBackend>,
            vad: Box::new(LoudVad),
            recognizer: Some(Box::new(move || {
                Ok(Box::new(recognizer) as Box<dyn SttEngine>)
            })),
            wake: Some(Box::new(FakeWake)),
        })
    }
}

/// Each sentence lasts the given time, in silence: the echo canceller has
/// nothing to remove from the test's microphone.
struct FakeEngine(Duration);

impl TtsEngine for FakeEngine {
    fn synthesize(&mut self, _text: &str, _lang: Lang) -> Result<Speech, TtsError> {
        let samples = usize::try_from(self.0.as_millis()).unwrap() * 16;
        Ok(Speech {
            samples: vec![0.0; samples],
            sample_rate: 16_000,
        })
    }
}

/// Plays in real time, checking the stop every 10 ms.
struct FakeOutput;

impl AudioOutput for FakeOutput {
    fn play(&mut self, speech: &Speech, stop: &CancellationToken) -> Result<(), OutputError> {
        for _ in 0..speech.samples.len() / 160 {
            if stop.is_cancelled() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

/// Speech is any frame louder than 0.05 on average.
struct LoudVad;

impl Vad for LoudVad {
    fn detect(&mut self, frame: &Frame) -> bool {
        frame.iter().map(|s| s.abs()).sum::<f32>()
            / f32::from(u16::try_from(FRAME_SAMPLES).unwrap())
            > 0.05
    }

    fn reset(&mut self) {}
}

/// Hears its text in any utterance, at once, and counts the samples fed.
struct FakeRecognizer {
    text: &'static str,
    fed: Arc<AtomicUsize>,
    said: bool,
}

impl SttEngine for FakeRecognizer {
    fn accept(&mut self, samples: &[f32]) -> Result<Vec<Transcript>, SttError> {
        self.fed.fetch_add(samples.len(), Ordering::SeqCst);
        if std::mem::replace(&mut self.said, true) {
            return Ok(Vec::new());
        }
        Ok(vec![Transcript {
            text: self.text.to_owned(),
            is_final: false,
            lang: Some(Lang::Fr),
        }])
    }

    fn finish(&mut self) -> Result<Vec<Transcript>, SttError> {
        self.said = false;
        Ok(Vec::new())
    }

    fn reset(&mut self) {
        self.said = false;
    }

    fn transcribe_short(
        &mut self,
        _take: &[f32],
        _lang: Lang,
    ) -> Result<Option<Transcript>, SttError> {
        Ok(None)
    }
}

/// Hears the wake word in any speech start.
struct FakeWake;

impl WakeWord for FakeWake {
    fn hear(&mut self, speech: &[SpeechEvent], _history: &AudioHistory) -> Result<bool, WakeError> {
        Ok(speech
            .iter()
            .any(|event| matches!(event, SpeechEvent::Start { .. })))
    }

    fn reset(&mut self) {}
}

/// A 440 Hz tone: speech for the fake detector, kept by the echo
/// canceller's high-pass filter.
fn tone(ms: usize) -> Vec<f32> {
    (0..ms * 16)
        .map(|i| {
            #[allow(clippy::cast_precision_loss, reason = "test signal")]
            let t = i as f32 / 16_000.0;
            0.3 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()
        })
        .collect()
}

/// Says `audio` into the microphone at its own pace, 32 ms at a time, so
/// its 1 s ring never overflows.
async fn say(sink: &Mutex<Option<SampleSink>>, audio: &[f32]) {
    for chunk in audio.chunks(512) {
        sink.lock()
            .as_mut()
            .expect("the microphone is open")
            .push_interleaved(chunk, |s| s);
        tokio::time::sleep(Duration::from_millis(32)).await;
    }
}

/// `speech_ms` of speech, then `silence_ms` of silence.
fn utterance(speech_ms: usize, silence_ms: usize) -> Vec<f32> {
    let mut audio = tone(speech_ms);
    audio.extend(vec![0.0_f32; silence_ms * 16]);
    audio
}

/// One 16 kHz mono microphone, or none; the test writes into its capture.
#[derive(Default)]
struct FakeAudio {
    plugged: AtomicBool,
    sink: Arc<Mutex<Option<SampleSink>>>,
}

fn microphone() -> AudioDevice {
    AudioDevice {
        id: "mic".to_owned(),
        name: "Microphone".to_owned(),
        is_default: true,
    }
}

impl AudioBackend for FakeAudio {
    fn input_devices(&self) -> Result<Vec<AudioDevice>, CaptureError> {
        Ok(if self.plugged.load(Ordering::SeqCst) {
            vec![microphone()]
        } else {
            Vec::new()
        })
    }

    fn open_input(&self, id: Option<&str>) -> Result<Box<dyn InputDevice>, CaptureError> {
        if !self.plugged.load(Ordering::SeqCst) {
            return Err(CaptureError::NoDevice);
        }
        if let Some(id) = id.filter(|id| *id != "mic") {
            return Err(CaptureError::DeviceNotFound { id: id.to_owned() });
        }
        Ok(Box::new(FakeInput {
            device: microphone(),
            sink: Arc::clone(&self.sink),
        }))
    }
}

struct FakeInput {
    device: AudioDevice,
    sink: Arc<Mutex<Option<SampleSink>>>,
}

impl InputDevice for FakeInput {
    fn device(&self) -> &AudioDevice {
        &self.device
    }

    fn format(&self) -> StreamFormat {
        StreamFormat {
            sample_rate: 16_000,
            channels: 1,
        }
    }

    fn start(self: Box<Self>, sink: SampleSink) -> Result<Box<dyn Send>, CaptureError> {
        *self.sink.lock() = Some(sink);
        Ok(Box::new(()))
    }
}

async fn next(events: &mut UnboundedReceiver<VoiceEvent>) -> VoiceEvent {
    tokio::time::timeout(PATIENCE, events.recv())
        .await
        .expect("no voice event")
        .expect("voice events closed")
}

fn failed(health: &VoiceHealth, part: &str) -> bool {
    matches!(health, VoiceHealth::Failed { reason } if reason.contains(part))
}

#[tokio::test]
async fn a_voice_that_fails_to_start_says_so_and_refuses_to_speak() {
    let voice = VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Fails, Start::Works)));
    let mut events = voice.take_events().unwrap();

    let health = voice.start(&CoreSettings::default()).await;

    assert!(failed(&health, "not installed"), "{health:?}");
    assert_eq!(next(&mut events).await, VoiceEvent::Health { health });
    let spoken = voice
        .speak("Bonjour.".to_owned(), TurnId::new("t1"), Lang::Fr)
        .await;
    assert!(
        matches!(&spoken, Err(VoiceError::Device(reason)) if reason.contains("not installed")),
        "{spoken:?}"
    );
    // The other commands still answer: Jarvis stays usable.
    voice.end_turn(TurnId::new("t1")).await;
    voice.stop().await;
    assert!(voice.set_mode(VoiceMode::Muted).await.is_ok());
    assert_eq!(voice.input_devices().await, vec![microphone()]);
}

#[tokio::test]
async fn a_listening_chain_that_fails_is_a_failure_while_speech_works() {
    let voice = VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Works, Start::Fails)));
    let health = voice.start(&CoreSettings::default()).await;
    assert!(failed(&health, "fake detector"), "{health:?}");
    voice
        .speak("Bonjour.".to_owned(), TurnId::new("t1"), Lang::Fr)
        .await
        .unwrap();
}

#[tokio::test]
async fn no_microphone_is_no_device_and_the_answers_are_still_spoken() {
    let voice =
        VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Works, Start::NoMicrophone)));
    let mut events = voice.take_events().unwrap();
    assert_eq!(
        voice.start(&CoreSettings::default()).await,
        VoiceHealth::NoDevice
    );
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::NoDevice
        }
    );
    voice
        .speak("Bonjour.".to_owned(), TurnId::new("t1"), Lang::Fr)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_sentence_before_the_start_is_refused_as_starting() {
    let voice = VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Works, Start::Works)));
    let spoken = voice
        .speak("Bonjour.".to_owned(), TurnId::new("t1"), Lang::Fr)
        .await;
    assert!(
        matches!(&spoken, Err(VoiceError::Device(reason)) if reason.contains("starting")),
        "{spoken:?}"
    );
}

#[tokio::test]
async fn a_started_voice_speaks_a_turn_and_ends_it() {
    let voice = VoiceServiceClient::new(Arc::new(FakeParts::new(Start::Works, Start::Works)));
    let mut events = voice.take_events().unwrap();
    assert_eq!(
        voice.start(&CoreSettings::default()).await,
        VoiceHealth::Ready
    );
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::Ready
        }
    );

    let turn = TurnId::new("t1");
    voice
        .speak("Bonjour.".to_owned(), turn.clone(), Lang::Fr)
        .await
        .unwrap();
    voice.end_turn(turn.clone()).await;

    assert_eq!(
        next(&mut events).await,
        VoiceEvent::TtsStarted {
            turn_id: turn.clone()
        }
    );
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::TtsEnded { turn_id: turn }
    );
}

#[tokio::test]
async fn an_utterance_in_an_active_conversation_reaches_the_core() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let sink = Arc::clone(&parts.microphone.sink);
    let fed = Arc::clone(&parts.fed);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.set_listen_state(ListenState::Active).await;
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    // 400 ms of speech, then the silence that ends the utterance.
    say(&sink, &utterance(400, 1_500)).await;

    assert_eq!(next(&mut events).await, VoiceEvent::SpeechStart);
    // The wake word is heard in a conversation too: it opens the window
    // again (JAR-107).
    assert_eq!(next(&mut events).await, VoiceEvent::Wake);
    let VoiceEvent::Final { text, lang, .. } = next(&mut events).await else {
        panic!("no voice.final");
    };
    assert_eq!((text.as_str(), lang), ("bonjour", Lang::Fr));
    // The recognizer heard the utterance's 6 400 samples of speech.
    assert!(fed.load(Ordering::SeqCst) >= 6_400, "{fed:?}");
}

#[tokio::test]
async fn nothing_is_heard_while_no_conversation_is_active() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let sink = Arc::clone(&parts.microphone.sink);
    let fed = Arc::clone(&parts.fed);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.set_mode(VoiceMode::Ptt).await.unwrap(); // no wake word either
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    say(&sink, &utterance(400, 1_500)).await;

    let heard = tokio::time::timeout(Duration::from_millis(300), events.recv()).await;
    assert!(heard.is_err(), "{heard:?}");
    // At rest, the recognizer costs nothing (ENF-02).
    assert_eq!(fed.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn the_wake_word_wakes_jarvis_at_rest() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let sink = Arc::clone(&parts.microphone.sink);
    let fed = Arc::clone(&parts.fed);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    say(&sink, &utterance(400, 1_500)).await;

    assert_eq!(next(&mut events).await, VoiceEvent::Wake);
    // At rest only the wake word listens: no request, no recognizer.
    let heard = tokio::time::timeout(Duration::from_millis(300), events.recv()).await;
    assert!(heard.is_err(), "{heard:?}");
    assert_eq!(fed.load(Ordering::SeqCst), 0);
}

/// Jarvis says a sentence of 5 s, then `audio` is said over him; returns
/// the events after `tts.started`, up to 1 s after the audio.
async fn over_jarvis(heard: &'static str, audio: &[f32]) -> Vec<VoiceEvent> {
    let mut parts = FakeParts::new(Start::Works, Start::Works);
    parts.heard = heard;
    parts.sentence = Duration::from_secs(5);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    // Push-to-talk, key up: no request, no wake word; only a barge-in can
    // come of what is said (EF-05).
    voice.set_mode(VoiceMode::Ptt).await.unwrap();
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    let turn = TurnId::new("t1");
    voice
        .speak("Il fera beau demain.".to_owned(), turn.clone(), Lang::Fr)
        .await
        .unwrap();
    voice.end_turn(turn.clone()).await;
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::TtsStarted { turn_id: turn }
    );

    say(&sink, audio).await;
    let mut after = Vec::new();
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_secs(1), events.recv()).await {
        let barge_in = event == VoiceEvent::BargeIn;
        after.push(event);
        if barge_in {
            // The core answers a barge-in with a stop (§6.2).
            voice.stop().await;
        }
    }
    after
}

#[tokio::test]
async fn a_voice_over_jarvis_cuts_him() {
    let after = over_jarvis("attends", &utterance(600, 300)).await;
    // Cut at the first word, long before his 5 s: `tts.ended` follows.
    assert_eq!(after.first(), Some(&VoiceEvent::BargeIn), "{after:?}");
    assert!(
        after
            .iter()
            .any(|event| matches!(event, VoiceEvent::TtsEnded { .. })),
        "{after:?}"
    );
}

#[tokio::test]
async fn jarvis_s_own_echo_does_not_cut_him() {
    let after = over_jarvis("il fera beau", &utterance(600, 300)).await;
    assert!(after.is_empty(), "{after:?}");
}

#[tokio::test]
async fn a_microphone_plugged_after_the_start_is_opened_by_the_next_setting() {
    let parts = FakeParts::new(Start::Works, Start::NoMicrophone);
    let audio = Arc::clone(&parts.microphone);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    assert_eq!(
        voice.start(&CoreSettings::default()).await,
        VoiceHealth::NoDevice
    );
    next(&mut events).await; // voice.health no_device

    audio.plugged.store(true, Ordering::SeqCst);
    assert_eq!(voice.input_devices().await, vec![microphone()]);
    let settings = CoreSettings {
        input_device: Some("mic".to_owned()),
        ..CoreSettings::default()
    };
    voice.configure(&settings).await.unwrap();

    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::Ready
        }
    );
}

#[tokio::test]
async fn muted_before_the_start_the_microphone_is_never_opened() {
    let parts = FakeParts::new(Start::Works, Start::NoMicrophone);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    voice.set_mode(VoiceMode::Muted).await.unwrap();
    // No microphone is needed while muted: nothing is missing.
    assert_eq!(
        voice.start(&CoreSettings::default()).await,
        VoiceHealth::Ready
    );
}

#[tokio::test]
async fn a_lost_microphone_is_not_reported_over_a_voice_that_failed() {
    let parts = FakeParts::new(Start::Fails, Start::Works);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    let health = voice.start(&CoreSettings::default()).await;
    assert!(failed(&health, "not installed"), "{health:?}");
    next(&mut events).await; // voice.health failed

    // Another microphone, missing: the thread keeps quiet, `failed` stays.
    let settings = CoreSettings {
        input_device: Some("gone".to_owned()),
        ..CoreSettings::default()
    };
    voice.configure(&settings).await.unwrap();
    let heard = tokio::time::timeout(Duration::from_millis(300), events.recv()).await;
    assert!(heard.is_err(), "{heard:?}");
}
