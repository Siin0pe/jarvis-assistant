//! A conversation that opens during an utterance, on fake parts: the
//! shortcut pressed while the user already speaks. The utterance starts
//! for the core when the gate opens (`voice.speech_start`), so the window
//! just opened hears its transcript however late it comes. The push-to-talk
//! key closes it: the voice says so once all it heard was sent.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;

use jarvis_protocol::{CoreSettings, ListenState, VoiceEvent, VoiceLink, VoiceMode};
use jarvis_voice::VoiceServiceClient;

#[path = "support/service.rs"]
#[expect(
    dead_code,
    reason = "the fakes serve tests/service.rs too; this binary uses a part"
)]
mod fakes;

use fakes::{FakeParts, Start, next, say, utterance};

#[tokio::test]
async fn a_conversation_opened_during_an_utterance_starts_it_for_the_core() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    // At rest, speech starts: the core is not told.
    say(&sink, &utterance(600, 0)).await;
    voice.set_listen_state(ListenState::Active).await;
    // The shortcut opened the conversation: the same utterance goes on.
    say(&sink, &utterance(400, 1_500)).await;

    assert_eq!(next(&mut events).await, VoiceEvent::SpeechStart);
    let VoiceEvent::Final { text, .. } = next(&mut events).await else {
        panic!("no voice.final");
    };
    assert_eq!(text, "bonjour");
}

#[tokio::test]
async fn a_key_released_is_answered_after_the_transcript_it_ended() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.set_mode(VoiceMode::Ptt).await.unwrap();
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health

    voice.push_to_talk(true).await;
    say(&sink, &utterance(1_000, 0)).await;
    voice.push_to_talk(false).await;
    assert_eq!(next(&mut events).await, VoiceEvent::SpeechStart);
    assert!(matches!(next(&mut events).await, VoiceEvent::Final { .. }));
    assert_eq!(next(&mut events).await, VoiceEvent::Released);

    // A tap: nothing was said, and the core still learns it.
    voice.push_to_talk(true).await;
    voice.push_to_talk(false).await;
    assert_eq!(next(&mut events).await, VoiceEvent::Released);
}
