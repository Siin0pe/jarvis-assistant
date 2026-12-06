//! The voice service behind `VoiceLink` (JAR-110), on fake parts: CI
//! machines have no sound device. A voice that fails to start says so in
//! `voice.health` and refuses to speak; one that starts speaks a turn and
//! ends it; an utterance heard while the conversation is active reaches the
//! recognizer and the core.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{
    AudioDevice, CoreSettings, Lang, ListenState, TurnId, VoiceError, VoiceEvent, VoiceHealth,
    VoiceLink, VoiceMode,
};
use jarvis_voice::{
    AudioBackend, AudioOutput, CaptureError, FRAME_SAMPLES, Frame, Heard, InputDevice,
    ListeningParts, OutputError, SampleSink, Speech, SpeechParts, StreamFormat, SttError,
    Transcriber, TtsEngine, TtsError, Vad, VoiceParts, VoiceServiceClient, VoiceStartError,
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
    transcripts: Arc<Mutex<Vec<usize>>>,
}

impl FakeParts {
    fn new(speech: Start, listening: Start) -> Self {
        Self {
            speech,
            listening,
            microphone: Arc::new(FakeAudio::default()),
            transcripts: Arc::default(),
        }
    }
}

impl VoiceParts for FakeParts {
    fn speech(&self, _settings: &CoreSettings) -> Result<SpeechParts, VoiceStartError> {
        match self.speech {
            Start::Fails => Err(VoiceStartError::NoVoice(
                "the fake voice is not installed".to_owned(),
            )),
            _ => Ok(SpeechParts {
                engine: Box::new(FakeEngine),
                output: Box::new(FakeOutput),
                switch: None,
            }),
        }
    }

    fn listening(&self) -> Result<ListeningParts, VoiceStartError> {
        if matches!(self.listening, Start::Fails) {
            return Err(VoiceStartError::Manifest("the fake detector".to_owned()));
        }
        self.microphone
            .plugged
            .store(!matches!(self.listening, Start::NoMicrophone));
        Ok(ListeningParts {
            audio: Arc::clone(&self.microphone) as Arc<dyn AudioBackend>,
            vad: Box::new(LoudVad),
            transcriber: Some(Box::new(FakeTranscriber(Arc::clone(&self.transcripts)))),
        })
    }
}

struct FakeEngine;

impl TtsEngine for FakeEngine {
    fn synthesize(&mut self, _text: &str, _lang: Lang) -> Result<Speech, TtsError> {
        Ok(Speech {
            samples: vec![0.1; 160],
            sample_rate: 16_000,
        })
    }
}

struct FakeOutput;

impl AudioOutput for FakeOutput {
    fn play(&mut self, _speech: &Speech, _stop: &CancellationToken) -> Result<(), OutputError> {
        Ok(())
    }
}

/// Speech is any frame louder than 0.05 on average.
struct LoudVad;

impl Vad for LoudVad {
    fn detect(&mut self, frame: &Frame) -> bool {
        frame.iter().map(|s| s.abs()).sum::<f32>() / FRAME_SAMPLES as f32 > 0.05
    }

    fn reset(&mut self) {}
}

/// Hears « bonjour » in any utterance, and records its length.
struct FakeTranscriber(Arc<Mutex<Vec<usize>>>);

impl Transcriber for FakeTranscriber {
    fn transcribe(&mut self, utterance: &[f32]) -> Result<Option<Heard>, SttError> {
        self.0.lock().push(utterance.len());
        Ok(Some(Heard {
            text: "bonjour".to_owned(),
            lang: Lang::Fr,
        }))
    }
}

/// One 16 kHz mono microphone, or none; the test writes into its capture.
#[derive(Default)]
struct FakeAudio {
    plugged: AtomicFlag,
    sink: Arc<Mutex<Option<SampleSink>>>,
}

#[derive(Default)]
struct AtomicFlag(std::sync::atomic::AtomicBool);

impl AtomicFlag {
    fn store(&self, value: bool) {
        self.0.store(value, std::sync::atomic::Ordering::SeqCst);
    }
    fn load(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::SeqCst)
    }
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
        Ok(if self.plugged.load() {
            vec![microphone()]
        } else {
            Vec::new()
        })
    }

    fn open_input(&self, id: Option<&str>) -> Result<Box<dyn InputDevice>, CaptureError> {
        if !self.plugged.load() {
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
    let transcripts = Arc::clone(&parts.transcripts);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.set_listen_state(ListenState::Active).await;
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    // 400 ms of speech, then 600 ms of silence: past the 500 ms that end it.
    let mut audio = vec![0.3_f32; 6_400];
    audio.extend(vec![0.0_f32; 9_600]);
    sink.lock()
        .as_mut()
        .expect("the microphone is open")
        .push_interleaved(&audio, |s| s);

    assert_eq!(next(&mut events).await, VoiceEvent::SpeechStart);
    let VoiceEvent::Final { text, lang, .. } = next(&mut events).await else {
        panic!("no voice.final");
    };
    assert_eq!((text.as_str(), lang), ("bonjour", Lang::Fr));
    // The utterance starts with the speech (no audio before it) and holds
    // its 6 400 samples of speech.
    assert!(transcripts.lock()[0] >= 6_400, "{:?}", transcripts.lock());
}

#[tokio::test]
async fn nothing_is_heard_while_no_conversation_is_active() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let sink = Arc::clone(&parts.microphone.sink);
    let transcripts = Arc::clone(&parts.transcripts);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    let mut audio = vec![0.3_f32; 6_400];
    audio.extend(vec![0.0_f32; 9_600]);
    sink.lock()
        .as_mut()
        .unwrap()
        .push_interleaved(&audio, |s| s);

    // The same audio as above is read within 1 s; nothing comes of it.
    let heard = tokio::time::timeout(Duration::from_secs(1), events.recv()).await;
    assert!(heard.is_err(), "{heard:?}");
    assert!(transcripts.lock().is_empty());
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

    audio.plugged.store(true);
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
