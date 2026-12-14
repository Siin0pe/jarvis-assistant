//! The listening models installed after the voice started (a first launch,
//! ADR-0080), or another recognition model chosen (ADR-0100): the voice
//! opens the listening part it could not, or loads the recognizer it lacks
//! or the one chosen, and Jarvis hears his name with no restart. On fake
//! parts.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::{
    CoreSettings, Lang, RecognitionModel, VoiceEvent, VoiceHealth, VoiceInfo, VoiceLink,
};
use jarvis_voice::{ListeningParts, SpeechParts, VoiceParts, VoiceServiceClient, VoiceStartError};
use parking_lot::Mutex;
use tokio::sync::mpsc::UnboundedReceiver;

#[path = "support/service.rs"]
#[expect(
    dead_code,
    reason = "the fakes serve tests/service.rs too; this binary uses a part"
)]
mod fakes;

use fakes::{FakeParts, Start, failed, next, say, utterance};

/// Says `Jarvis, quelle heure est-il ?` into the microphone and returns
/// what the voice sent.
async fn call(
    sink: &parking_lot::Mutex<Option<jarvis_voice::SampleSink>>,
    events: &mut UnboundedReceiver<VoiceEvent>,
) -> Vec<VoiceEvent> {
    say(sink, &utterance(400, 1_500)).await;
    let mut seen = Vec::new();
    while let Ok(Some(event)) =
        tokio::time::timeout(Duration::from_millis(500), events.recv()).await
    {
        if !matches!(event, VoiceEvent::SpeechStart) {
            seen.push(event);
        }
    }
    seen
}

fn woke(seen: &[VoiceEvent]) -> bool {
    matches!(seen, [VoiceEvent::Wake, VoiceEvent::Final { text, .. }] if text.contains("heure"))
}

#[tokio::test]
async fn listening_opened_once_its_models_are_installed_hears_the_name() {
    let parts = FakeParts {
        heard: "Jarvis, quelle heure est-il ?",
        ..FakeParts::new(Start::Works, Start::Works)
    };
    parts.models_missing.store(true, Ordering::SeqCst);
    let missing = Arc::clone(&parts.models_missing);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();

    let health = voice.start(&CoreSettings::default()).await;
    assert!(matches!(health, VoiceHealth::Failed { .. }), "{health:?}");
    assert_eq!(next(&mut events).await, VoiceEvent::Health { health });

    missing.store(false, Ordering::SeqCst);
    voice.listening_installed();
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::Ready
        }
    );
    let seen = call(&sink, &mut events).await;
    assert!(woke(&seen), "{seen:?}");
}

#[tokio::test]
async fn a_recognizer_installed_after_the_start_is_loaded_and_hears_the_name() {
    let parts = FakeParts {
        heard: "Jarvis, quelle heure est-il ?",
        ..FakeParts::new(Start::Works, Start::Works)
    };
    parts.no_recognizer.store(true, Ordering::SeqCst);
    let missing = Arc::clone(&parts.no_recognizer);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();

    let health = voice.start(&CoreSettings::default()).await;
    assert!(failed(&health, "speech recognition"), "{health:?}");
    assert_eq!(next(&mut events).await, VoiceEvent::Health { health });
    // Without a recognizer the name is not heard.
    assert!(!woke(&call(&sink, &mut events).await));

    missing.store(false, Ordering::SeqCst);
    voice.listening_installed();
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::Ready
        }
    );
    let seen = call(&sink, &mut events).await;
    assert!(woke(&seen), "{seen:?}");
}

#[tokio::test]
async fn models_installed_before_the_start_change_nothing() {
    let parts = FakeParts {
        heard: "Jarvis, quelle heure est-il ?",
        ..FakeParts::new(Start::Works, Start::Works)
    };
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    assert_eq!(
        voice.start(&CoreSettings::default()).await,
        VoiceHealth::Ready
    );
    next(&mut events).await;

    voice.listening_installed();
    let seen = call(&sink, &mut events).await;
    assert!(woke(&seen), "one wake, no second health: {seen:?}");
}

/// The fake parts, with the model of each recognizer load that ran.
struct Recorded {
    parts: FakeParts,
    loads: Arc<Mutex<Vec<RecognitionModel>>>,
}

impl VoiceParts for Recorded {
    fn speech(&self, voices: &BTreeMap<Lang, String>) -> Result<SpeechParts, VoiceStartError> {
        self.parts.speech(voices)
    }

    fn listening(&self, recognition: RecognitionModel) -> Result<ListeningParts, VoiceStartError> {
        let mut listening = self.parts.listening(recognition)?;
        let loads = Arc::clone(&self.loads);
        listening.recognizer = listening.recognizer.map(|load| {
            Box::new(move || {
                loads.lock().push(recognition);
                load()
            }) as jarvis_voice::LoadRecognizer
        });
        Ok(listening)
    }

    fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceStartError> {
        self.parts.voices()
    }
}

/// Waits until `loads` holds `expected`.
async fn loaded(loads: &Mutex<Vec<RecognitionModel>>, expected: &[RecognitionModel]) {
    let waited = tokio::time::timeout(fakes::PATIENCE, async {
        while loads.lock().as_slice() != expected {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await;
    assert!(waited.is_ok(), "{:?}, not {expected:?}", loads.lock());
}

#[tokio::test]
async fn another_recognition_model_chosen_is_loaded_without_a_restart_and_only_once() {
    let loads = Arc::new(Mutex::new(Vec::new()));
    let parts = FakeParts {
        heard: "Jarvis, quelle heure est-il ?",
        ..FakeParts::new(Start::Works, Start::Works)
    };
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(Recorded {
        parts,
        loads: Arc::clone(&loads),
    }));
    let mut events = voice.take_events().unwrap();
    let mut settings = CoreSettings::default();
    assert_eq!(voice.start(&settings).await, VoiceHealth::Ready);
    next(&mut events).await;
    assert_eq!(loads.lock().as_slice(), [RecognitionModel::Light]);

    settings.recognition_model = RecognitionModel::Heavy;
    voice.configure(&settings).await.unwrap();
    loaded(&loads, &[RecognitionModel::Light, RecognitionModel::Heavy]).await;
    // The recognizer swapped, the voice says it is ready again.
    let mut seen = call(&sink, &mut events).await;
    seen.retain(|event| {
        !matches!(
            event,
            VoiceEvent::Health {
                health: VoiceHealth::Ready
            }
        )
    });
    assert!(woke(&seen), "{seen:?}");

    // The same model again, and its install reported: nothing reloads.
    voice.configure(&settings).await.unwrap();
    voice.listening_installed();
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(
        loads.lock().as_slice(),
        [RecognitionModel::Light, RecognitionModel::Heavy]
    );
}
