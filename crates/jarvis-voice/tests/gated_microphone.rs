//! A microphone whose signal a noise suppressor gates to digital silence
//! between the words is listed as processed once the listening thread has
//! heard it. On fake parts, with a synthetic voice.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{AudioDevice, CoreSettings, VoiceLink};
use jarvis_voice::{SampleSink, VoiceServiceClient};
use parking_lot::Mutex;

#[path = "support/service.rs"]
#[expect(
    dead_code,
    reason = "the fakes serve tests/service.rs too; this binary uses a part"
)]
mod fakes;

use fakes::{FakeParts, PATIENCE, Start, microphone, next, tone};

/// 12 s of speech in bursts of 600 ms, each followed by 400 ms of `pause`.
fn speech(pause: impl Fn(usize) -> Vec<f32>) -> Vec<f32> {
    let mut audio = Vec::new();
    for _ in 0..12 {
        audio.extend(tone(600));
        audio.extend(pause(400));
    }
    audio
}

/// Plays `audio` into the microphone four times faster than real time:
/// the capture's ring holds seconds, the thread reads it every frame.
async fn play(sink: &Mutex<Option<SampleSink>>, audio: &[f32]) {
    for chunk in audio.chunks(2_048) {
        sink.lock()
            .as_mut()
            .expect("the microphone is open")
            .push_interleaved(chunk, |s| s);
        tokio::time::sleep(Duration::from_millis(32)).await;
    }
}

/// The microphones `voice` lists once `audio` was played into it.
async fn listed_after(audio: &[f32]) -> Vec<AudioDevice> {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health
    play(&sink, audio).await;
    // The thread reads what was played within a few frames.
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let devices = voice.input_devices().await;
        if devices.iter().any(|device| device.processed) || tokio::time::Instant::now() >= deadline
        {
            return devices;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn a_voice_gated_to_digital_silence_marks_its_microphone_processed() {
    let devices = listed_after(&speech(|ms| vec![0.0; ms * 16])).await;
    assert_eq!(
        devices,
        vec![AudioDevice {
            processed: true,
            ..microphone()
        }]
    );
}

#[tokio::test]
async fn a_voice_over_a_room_noise_leaves_its_microphone_direct() {
    // A room's noise at −70 dBFS between the words, never digital silence.
    let room = |ms: usize| {
        (0..ms * 16)
            .map(|i| if i % 2 == 0 { 0.000_3 } else { -0.000_3 })
            .collect()
    };
    assert_eq!(listed_after(&speech(room)).await, vec![microphone()]);
}
