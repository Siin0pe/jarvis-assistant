//! The listening models installed after the voice started (a first launch,
//! JAR-91, ADR-0080): the voice opens the listening part it could not, or
//! loads the recognizer it lacked, and Jarvis hears his name with no
//! restart. On fake parts.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::{CoreSettings, VoiceEvent, VoiceHealth, VoiceLink};
use jarvis_voice::VoiceServiceClient;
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
