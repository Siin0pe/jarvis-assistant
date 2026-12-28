//! What a follow-up window hears, on tokio's paused clock: in the window an
//! answer opened, the user's reply is heard whatever its cue, a flow of
//! speech is neither heard nor counted and the window keeps its end, and a
//! television that talks in each window starts 3 turns at most, and an
//! interruption of Jarvis is heard however long it is; in the
//! window a wake opened, every transcript with a word is heard.

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::said;
use crate::support::time;

use std::sync::Arc;

use jarvis_core::{Cue, EventBus, FollowUp, ListenController, ListenTimeouts, WakeSource};
use jarvis_protocol::mock::MockVoiceLink;
use jarvis_protocol::{Event, EventEnvelope, ListenState, TurnId};
use said::said;
use time::after;
use tokio::sync::broadcast;

struct Setup {
    listen: Arc<ListenController>,
    voice: Arc<MockVoiceLink>,
    events: broadcast::Receiver<EventEnvelope>,
}

/// Jarvis woken by the shortcut, its events read, then the request said
/// after the wake heard and answered: a follow-up window is open.
async fn answered() -> Setup {
    let voice = Arc::new(MockVoiceLink::default());
    let bus = EventBus::new();
    let mut events = bus.subscribe();
    let listen = ListenController::new(voice.clone(), bus, ListenTimeouts::default());
    assert_eq!(listen.wake(WakeSource::Shortcut).await, ListenState::Active);
    while events.try_recv().is_ok() {}
    assert!(
        listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
    let turn = TurnId::new("t0");
    listen.on_turn_started(turn.clone()).await;
    listen.on_turn_ended(&turn).await;
    Setup {
        listen,
        voice,
        events,
    }
}

/// The next event is `listen.state { idle }`, and the voice was told.
fn rested(s: &mut Setup) {
    assert_eq!(
        s.events.try_recv().unwrap().event,
        Event::ListenState {
            state: ListenState::Idle
        }
    );
    assert!(s.events.try_recv().is_err(), "nothing else, nothing said");
    assert_eq!(s.voice.listen_state(), ListenState::Idle);
}

#[tokio::test(start_paused = true)]
async fn a_reply_with_no_cue_is_heard_in_the_window_an_answer_opened() {
    let s = answered().await;
    // More than 4 words, no « tu », no word of the exchange: the user's
    // answer all the same.
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::None)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn a_television_with_no_cue_starts_three_turns_at_most() {
    let mut s = answered().await;
    for sentence in 1..=3 {
        assert!(
            s.listen
                .hears_final(said(FollowUp::Answers(Cue::None)))
                .await,
            "sentence {sentence}"
        );
        let turn = TurnId::new(format!("t{sentence}"));
        s.listen.on_turn_started(turn.clone()).await;
        s.listen.on_turn_ended(&turn).await;
    }
    rested(&mut s);
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::None)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn a_flow_of_speech_is_neither_heard_nor_counted() {
    let mut s = answered().await;
    for _ in 0..5 {
        assert!(!s.listen.hears_final(said(FollowUp::Flow)).await);
    }
    assert!(s.listen.hears_requests());
    assert!(s.events.try_recv().is_err(), "no state changed");
    // The three replies without « Jarvis » are still to come: the third
    // closes the window, and its answer takes Jarvis back to rest.
    for reply in 1..=3 {
        assert!(
            s.listen
                .hears_final(said(FollowUp::Answers(Cue::Short)))
                .await,
            "reply {reply}"
        );
        let turn = TurnId::new(format!("t{reply}"));
        s.listen.on_turn_started(turn.clone()).await;
        s.listen.on_turn_ended(&turn).await;
    }
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_window_that_hears_a_flow_of_speech_keeps_its_end() {
    let mut s = answered().await;
    after(10_000).await;
    assert!(!s.listen.hears_final(said(FollowUp::Flow)).await);
    after(9_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_flow_of_speech_after_the_window_ended_takes_jarvis_back_to_rest() {
    let mut s = answered().await;
    // Speech starts in the window, which ends while it is said.
    after(19_000).await;
    s.listen.on_speech_start().await;
    after(2_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(!s.listen.hears_final(said(FollowUp::Flow)).await);
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn in_the_window_a_wake_opened_every_transcript_is_heard() {
    let mut s = answered().await;
    // « Jarvis » again in the conversation: the request said with it is
    // heard however long it is.
    s.listen.wake(WakeSource::WakeWord).await;
    while s.events.try_recv().is_ok() {}
    assert!(s.listen.hears_final(said(FollowUp::Flow)).await);
}

#[tokio::test(start_paused = true)]
async fn a_transcript_with_no_word_is_never_a_request_and_keeps_the_window() {
    let mut s = answered().await;
    after(10_000).await;
    for _ in 0..5 {
        assert!(!s.listen.hears_final(said(FollowUp::Empty)).await);
    }
    assert!(s.events.try_recv().is_err(), "no state changed");
    after(9_999).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    after(2).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_transcript_with_no_word_after_a_wake_is_no_request() {
    let voice = Arc::new(MockVoiceLink::default());
    let listen = ListenController::new(voice, EventBus::new(), ListenTimeouts::default());
    assert_eq!(listen.wake(WakeSource::WakeWord).await, ListenState::Active);
    assert!(!listen.hears_final(said(FollowUp::Empty)).await);
    // The request said next is still heard.
    assert!(
        listen
            .hears_final(said(FollowUp::Answers(Cue::Short)))
            .await
    );
}

#[tokio::test(start_paused = true)]
async fn a_transcript_with_no_word_after_the_window_ended_takes_jarvis_back_to_rest() {
    let mut s = answered().await;
    after(19_000).await;
    s.listen.on_speech_start().await;
    after(2_000).await;
    assert_eq!(s.listen.state(), ListenState::Active);
    assert!(!s.listen.hears_final(said(FollowUp::Empty)).await);
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn an_interruption_past_200_characters_is_heard() {
    let s = answered().await;
    // The user cuts Jarvis and goes on talking: a long transcript, said to
    // him all the same.
    s.listen.on_speech_start().await;
    s.listen.on_barge_in().await;
    assert!(s.listen.hears_final(said(FollowUp::Flow)).await);
    // The next utterance did not cut him: a flow again.
    s.listen.on_speech_start().await;
    assert!(!s.listen.hears_final(said(FollowUp::Flow)).await);
}

#[tokio::test(start_paused = true)]
async fn a_question_past_the_bound_hears_its_answer_and_nothing_else() {
    let mut s = answered().await;
    // Three requests without « Jarvis »: the third asks on a card.
    for _ in 0..3 {
        assert!(
            s.listen
                .hears_final(said(FollowUp::Answers(Cue::None)))
                .await
        );
        s.listen.on_turn_started(TurnId::new("asks")).await;
        s.listen.on_question().await;
    }
    // A television starts no fourth turn, and the window keeps its end.
    assert!(
        !s.listen
            .hears_final(said(FollowUp::Answers(Cue::None)))
            .await
    );
    assert!(!s.listen.hears_final(said(FollowUp::Flow)).await);
    assert!(
        s.listen
            .hears_final(said(FollowUp::Answers(Cue::Command)))
            .await
    );
    // The answer that follows opens no window, as before.
    s.listen.on_turn_ended(&TurnId::new("asks")).await;
    rested(&mut s);
}

#[tokio::test(start_paused = true)]
async fn a_question_opens_no_window_at_rest() {
    let mut s = answered().await;
    after(20_001).await;
    rested(&mut s);
    // Asked by a typed request.
    s.listen.on_turn_started(TurnId::new("asks")).await;
    s.listen.on_question().await;
    assert!(!s.listen.hears_requests());
}
