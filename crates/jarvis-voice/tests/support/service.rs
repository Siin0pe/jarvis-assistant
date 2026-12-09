//! Fake parts for the voice service's tests: a voice, a microphone, a
//! recognizer and a wake word that need no sound device and no model.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use jarvis_protocol::{AudioDevice, Lang, VoiceEvent, VoiceHealth, VoiceInfo};
use jarvis_voice::{
    AudioBackend, AudioHistory, AudioOutput, CaptureError, FRAME_SAMPLES, Frame, InputDevice,
    ListeningParts, OutputError, SampleSink, SharedSensitivity, ShortStep, Speech, SpeechEvent,
    SpeechParts, StreamFormat, SttEngine, SttError, Transcript, TtsEngine, TtsError, Vad,
    VoiceParts, VoiceStartError, WakeError, WakeWord,
};
use parking_lot::Mutex;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio_util::sync::CancellationToken;

pub(crate) const PATIENCE: Duration = Duration::from_secs(5);

/// What the fake parts give at start.
#[derive(Clone, Copy)]
pub(crate) enum Start {
    Works,
    Fails,
    NoMicrophone,
}

pub(crate) struct FakeParts {
    pub(crate) speech: Start,
    pub(crate) listening: Start,
    pub(crate) microphone: Arc<FakeAudio>,
    /// What the recognizer hears in any utterance.
    pub(crate) heard: &'static str,
    /// Samples the recognizer was given.
    pub(crate) fed: Arc<AtomicUsize>,
    /// How long each sentence plays.
    pub(crate) sentence: Duration,
    /// While set, the recognizer's load waits: a test sets it to keep the
    /// load under way (JAR-139).
    pub(crate) load_held: Arc<AtomicBool>,
    /// Set once the recognizer's load began.
    pub(crate) loading: Arc<AtomicBool>,
    /// The recognizer's model is missing: its load fails.
    pub(crate) no_recognizer: bool,
    /// Which speech event the wake word fires on.
    pub(crate) wake: FakeWake,
}

impl FakeParts {
    pub(crate) fn new(speech: Start, listening: Start) -> Self {
        Self {
            speech,
            listening,
            microphone: Arc::new(FakeAudio::default()),
            heard: "bonjour",
            fed: Arc::default(),
            sentence: Duration::from_millis(10),
            load_held: Arc::default(),
            loading: Arc::default(),
            no_recognizer: false,
            wake: FakeWake::AtStart,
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

    fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceStartError> {
        Ok(voices())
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
        let held = Arc::clone(&self.load_held);
        let loading = Arc::clone(&self.loading);
        let no_recognizer = self.no_recognizer;
        Ok(ListeningParts {
            audio: Arc::clone(&self.microphone) as Arc<dyn AudioBackend>,
            vad: Box::new(LoudVad),
            recognizer: Some(Box::new(move || {
                loading.store(true, Ordering::SeqCst);
                while held.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                if no_recognizer {
                    return Err(SttError::ModelNotFound {
                        path: "nemotron".into(),
                    });
                }
                Ok(Box::new(recognizer) as Box<dyn SttEngine>)
            })),
            wake: Some(Box::new(self.wake)),
        })
    }
}

/// Each sentence lasts the given time, in silence: the echo canceller has
/// nothing to remove from the test's microphone.
pub(crate) struct FakeEngine(Duration);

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
pub(crate) struct FakeOutput;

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
pub(crate) struct LoudVad;

impl Vad for LoudVad {
    fn detect(&mut self, frame: &Frame) -> bool {
        frame.iter().map(|s| s.abs()).sum::<f32>()
            / f32::from(u16::try_from(FRAME_SAMPLES).unwrap())
            > 0.05
    }

    fn reset(&mut self) {}
}

/// Hears its text in any utterance, at once, and counts the samples fed.
pub(crate) struct FakeRecognizer {
    pub(crate) text: &'static str,
    pub(crate) fed: Arc<AtomicUsize>,
    pub(crate) said: bool,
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

    fn start_short(&mut self, _take: &[f32], _lang: Lang) {}

    fn step_short(&mut self) -> Result<ShortStep, SttError> {
        Ok(ShortStep::Done(None))
    }

    fn cancel_short(&mut self) {}
}

/// Hears the wake word in any speech: as it starts, or only in the block
/// that ends it, as a score that passes on the last 80 ms of a word does
/// (JAR-229).
#[derive(Debug, Clone, Copy)]
pub(crate) enum FakeWake {
    AtStart,
    AtEnd,
}

impl WakeWord for FakeWake {
    fn hear(
        &mut self,
        speech: &[SpeechEvent],
        _history: &AudioHistory,
    ) -> Result<Option<u64>, WakeError> {
        Ok(speech.iter().find_map(|event| match (*self, *event) {
            (Self::AtStart, SpeechEvent::Start { detected_at, .. }) => Some(detected_at),
            (Self::AtEnd, SpeechEvent::End { at }) => Some(at),
            _ => None,
        }))
    }

    fn reset(&mut self) {}
}

/// A 440 Hz tone: speech for the fake detector, kept by the echo
/// canceller's high-pass filter.
pub(crate) fn tone(ms: usize) -> Vec<f32> {
    (0..ms * 16)
        .map(|i| {
            #[expect(clippy::cast_precision_loss, reason = "test signal")]
            let t = i as f32 / 16_000.0;
            0.3 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()
        })
        .collect()
}

/// Says `audio` into the microphone at its own pace, 32 ms at a time, so
/// its 1 s ring never overflows.
pub(crate) async fn say(sink: &Mutex<Option<SampleSink>>, audio: &[f32]) {
    for chunk in audio.chunks(512) {
        sink.lock()
            .as_mut()
            .expect("the microphone is open")
            .push_interleaved(chunk, |s| s);
        tokio::time::sleep(Duration::from_millis(32)).await;
    }
}

/// `speech_ms` of speech, then `silence_ms` of silence.
pub(crate) fn utterance(speech_ms: usize, silence_ms: usize) -> Vec<f32> {
    let mut audio = tone(speech_ms);
    audio.extend(vec![0.0_f32; silence_ms * 16]);
    audio
}

/// One 16 kHz mono microphone, or none; the test writes into its capture.
#[derive(Default)]
pub(crate) struct FakeAudio {
    pub(crate) plugged: AtomicBool,
    pub(crate) sink: Arc<Mutex<Option<SampleSink>>>,
}

/// The voices the fake parts list, one not installed (JAR-171).
pub(crate) fn voices() -> Vec<VoiceInfo> {
    vec![VoiceInfo {
        id: "fake-fr".to_owned(),
        lang: Lang::Fr,
        name: "Fausse".to_owned(),
        installed: false,
    }]
}

pub(crate) fn microphone() -> AudioDevice {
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

pub(crate) struct FakeInput {
    pub(crate) device: AudioDevice,
    pub(crate) sink: Arc<Mutex<Option<SampleSink>>>,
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

pub(crate) async fn next(events: &mut UnboundedReceiver<VoiceEvent>) -> VoiceEvent {
    tokio::time::timeout(PATIENCE, events.recv())
        .await
        .expect("no voice event")
        .expect("voice events closed")
}

impl FakeParts {
    /// Holds the recognizer's load until the returned guard is dropped.
    pub(crate) fn hold_load(&self) -> Release {
        self.load_held.store(true, Ordering::SeqCst);
        Release(Arc::clone(&self.load_held))
    }
}

/// Waits until the recognizer's load has begun.
pub(crate) async fn loading_began(loading: &AtomicBool) {
    tokio::time::timeout(PATIENCE, async {
        while !loading.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the recognizer never started loading");
}

/// Lets a held recognizer load go on when dropped, so a test that fails
/// while it holds the load fails instead of hanging.
pub(crate) struct Release(pub(crate) Arc<AtomicBool>);

impl Drop for Release {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

pub(crate) fn failed(health: &VoiceHealth, part: &str) -> bool {
    matches!(health, VoiceHealth::Failed { reason } if reason.contains(part))
}
