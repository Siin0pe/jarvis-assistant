//! The microphone's level before the listening thread runs: the journey's
//! microphone step draws it from the moment a microphone is chosen, while
//! the listening models still download. On fake parts.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::{CoreSettings, VoiceEvent, VoiceHealth, VoiceLevels, VoiceLink, VoiceMode};
use jarvis_voice::{SampleSink, VoiceServiceClient};
use parking_lot::Mutex;
use tokio::sync::watch;

#[path = "support/service.rs"]
#[expect(
    dead_code,
    reason = "the fakes serve tests/service.rs too; this binary uses a part"
)]
mod fakes;

use fakes::{FakeParts, PATIENCE, Start, next, tone};

/// Says a tone into the microphone, 32 ms at a time, until the level the
/// voice publishes rises above 0. False when it never does.
async fn level_rises(
    sink: &Mutex<Option<SampleSink>>,
    levels: &mut watch::Receiver<VoiceLevels>,
) -> bool {
    let audio = tone(32);
    tokio::time::timeout(PATIENCE, async {
        loop {
            if let Some(sink) = sink.lock().as_mut() {
                sink.push_interleaved(&audio, |s| s);
            }
            tokio::time::sleep(Duration::from_millis(32)).await;
            if levels.borrow_and_update().input > 0 {
                return;
            }
        }
    })
    .await
    .is_ok()
}

/// A microphone plugged, and no listening model installed: the listening
/// part cannot open.
fn without_listening_models() -> FakeParts {
    let parts = FakeParts::new(Start::Works, Start::Works);
    parts.microphone.plugged.store(true, Ordering::SeqCst);
    parts.models_missing.store(true, Ordering::SeqCst);
    parts
}

#[tokio::test]
async fn the_level_moves_before_the_voice_starts() {
    let parts = without_listening_models();
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut levels = voice.levels();

    voice.report_levels(true).await;

    assert!(level_rises(&sink, &mut levels).await);
}

#[tokio::test]
async fn the_level_moves_while_the_listening_models_download_and_once_they_are_in() {
    let parts = without_listening_models();
    let missing = Arc::clone(&parts.models_missing);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    let mut levels = voice.levels();
    voice.report_levels(true).await;

    let health = voice.start(&CoreSettings::default()).await;
    assert!(matches!(health, VoiceHealth::Failed { .. }), "{health:?}");
    assert_eq!(next(&mut events).await, VoiceEvent::Health { health });
    assert!(level_rises(&sink, &mut levels).await, "while they download");

    missing.store(false, Ordering::SeqCst);
    voice.listening_installed();
    assert_eq!(
        next(&mut events).await,
        VoiceEvent::Health {
            health: VoiceHealth::Ready
        }
    );
    voice.report_levels(false).await;
    voice.report_levels(true).await;
    assert!(level_rises(&sink, &mut levels).await, "once they are in");
}

#[tokio::test]
async fn the_microphone_stays_closed_while_no_level_is_reported_or_it_is_muted() {
    let parts = without_listening_models();
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut levels = voice.levels();

    voice.set_mode(VoiceMode::Muted).await.unwrap();
    voice.report_levels(true).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(sink.lock().is_none(), "muted");

    voice.report_levels(false).await;
    voice.set_mode(VoiceMode::Listen).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(sink.lock().is_none(), "not reported");

    voice.report_levels(true).await;
    assert!(level_rises(&sink, &mut levels).await);
}

#[tokio::test]
async fn the_microphones_are_listed_before_the_listening_models_are_installed() {
    let voice = VoiceServiceClient::new(Arc::new(without_listening_models()));

    assert_eq!(voice.input_devices().await, vec![fakes::microphone()]);
}
