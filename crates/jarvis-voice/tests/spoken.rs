//! What the voice is given to synthesize: the sentence read out, its
//! numbers and Roman numerals in words. On fake parts.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;

use jarvis_protocol::{CoreSettings, Lang, TurnId, VoiceEvent, VoiceHealth, VoiceLink};
use jarvis_voice::VoiceServiceClient;

#[path = "support/service.rs"]
#[expect(
    dead_code,
    reason = "the fakes serve tests/service.rs too; this binary uses a part"
)]
mod fakes;

use fakes::{FakeParts, Start, next};

/// The voice reads numbers and Roman numerals in words: a voice that reads
/// letters only would skip « XIV » and « 14h30 ».
#[tokio::test]
async fn the_voice_reads_numbers_and_roman_numerals_in_words() {
    let parts = FakeParts::new(Start::Works, Start::Works);
    let synthesized = Arc::clone(&parts.synthesized);
    let voice = VoiceServiceClient::new(Arc::new(parts));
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
        .speak(
            "Louis XIV se levait à 7h30.".to_owned(),
            turn.clone(),
            Lang::Fr,
        )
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

    assert_eq!(
        *synthesized.lock(),
        ["Louis quatorze se levait à sept heures trente."]
    );
}
