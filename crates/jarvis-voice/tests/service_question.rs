//! A card's question behind the turn's words, through the whole service on
//! its fakes: the voice counts as speaking until both are over (ADR-0157).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::{CoreSettings, Lang, ListenState, TurnId, VoiceEvent, VoiceLink};
use jarvis_voice::VoiceServiceClient;

#[path = "support/service.rs"]
#[expect(dead_code, reason = "this file uses a part of the support only")]
mod fakes;

use fakes::{FakeParts, Start, next, say, utterance};

#[tokio::test]
async fn a_question_that_never_sounds_leaves_a_lone_yes_heard() {
    let mut parts = FakeParts::new(Start::Works, Start::Works);
    parts.heard = "oui";
    parts.sentence = Duration::from_secs(1);
    let sink = Arc::clone(&parts.microphone.sink);
    let voice = VoiceServiceClient::new(Arc::new(parts));
    let mut events = voice.take_events().unwrap();
    voice.start(&CoreSettings::default()).await;
    next(&mut events).await; // voice.health
    voice.set_listen_state(ListenState::Active).await;

    let (turn, question) = (TurnId::new("t1"), TurnId::new("q1"));
    let speak = |text: &str, turn: &TurnId| voice.speak(text.to_owned(), turn.clone(), Lang::Fr);
    speak("Je regarde.", &turn).await.unwrap();
    fakes::sounds(&mut events, &turn).await;
    // Handed over and ended while the turn's words sound.
    speak("silent", &question).await.unwrap();
    voice.end_turn(question.clone()).await;
    loop {
        if next(&mut events).await
            == (VoiceEvent::TtsSilent {
                turn_id: question.clone(),
            })
        {
            break;
        }
    }

    // The turn goes on: it waits for this answer.
    say(&sink, &utterance(600, 1_500)).await;
    let mut heard = Vec::new();
    while let Ok(Some(event)) = tokio::time::timeout(Duration::from_secs(1), events.recv()).await {
        heard.push(event);
    }
    assert!(
        heard
            .iter()
            .any(|event| matches!(event, VoiceEvent::Final { text, .. } if text == "oui")),
        "{heard:?}"
    );
    // He had finished: there is nothing of the turn to cut.
    assert!(!heard.contains(&VoiceEvent::BargeIn), "{heard:?}");
}
