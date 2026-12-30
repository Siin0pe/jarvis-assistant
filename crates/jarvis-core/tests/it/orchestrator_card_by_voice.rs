//! Accepting a card aloud: the question's end opens a window while the turn
//! waits, and the user's words over the question, or after it, cut the voice
//! and never the card they answer (ADR-0157).

use crate::support::asked;
use crate::support::orchestrator as support;
use crate::support::time;

use asked::{Asked, ended, said_at};
use jarvis_protocol::{Command, Event, Lang, UserInput, VoiceEvent};
use support::said;
use time::after;

#[tokio::test(start_paused = true)]
async fn words_over_the_question_answer_its_card() {
    for words in [
        "Oui, supprime-le.",
        "Euh, oui, supprime.",
        "Oui.",
        "Oui, d'accord.",
        "Oui, Jarvis.",
    ] {
        let mut s = Asked::start(true).await;
        s.sounds(2_000).await;
        // The voice hears the user's first words, then the whole sentence.
        s.hears(VoiceEvent::BargeIn).await;
        assert!(s.voice.stops() >= 1, "Jarvis is silent at once");
        // The end of his voice still rings in the room meanwhile.
        s.hears(said_at(words, 600)).await;
        s.accepted();
        let turn_id = s.turn_id.clone();
        assert!(!ended(&s.seen(), &turn_id), "the turn goes on");
    }
}

#[tokio::test(start_paused = true)]
async fn an_agreement_after_the_question_accepts_its_card() {
    for words in [
        "D'accord.",
        "Ok.",
        "Euh, d'accord, merci.",
        "All right.",
        "Supprime-le.",
        "Supprime.",
        "D'accord, supprime-le.",
    ] {
        let mut s = Asked::start(true).await;
        s.sounds(500).await;
        s.clock.advance(1_000);
        s.is_silent().await;
        // Past the time a request is heard, its answer still is.
        after(50_000).await;
        s.hears(said_at(words, 1_600)).await;
        s.accepted();
        let turn_id = s.turn_id.clone();
        assert!(!ended(&s.seen(), &turn_id), "{words}: the turn goes on");

        // Typed, nothing is his echo.
        let s = Asked::start(true).await;
        let typed = Command::typed(words.into());
        s.takes(typed).await;
        s.accepted();
    }
}

#[tokio::test(start_paused = true)]
async fn an_agreement_that_names_another_step_is_a_request() {
    let mut s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("D'accord, envoie-le.", Lang::Fr)).await;
    assert_eq!(s.cards.decided(), []);
    let turn_id = s.turn_id.clone();
    assert!(ended(&s.seen(), &turn_id), "the model reads it");
}

#[tokio::test(start_paused = true)]
async fn the_question_said_opens_a_window_for_its_answer() {
    let s = Asked::start(true).await;
    // Its end is reported while the turn waits.
    assert_eq!(s.voice.ended(), [s.question()]);
    // The window the wake opened (8 s) is long closed.
    s.sounds(6_000).await;
    after(4_000).await;
    s.is_silent().await;
    // The user reads the card, and the room talks meanwhile.
    after(50_000).await;
    s.hears(said("Il fait beau à Paris aujourd'hui.", Lang::Fr))
        .await;
    after(9_000).await;
    s.hears(VoiceEvent::SpeechStart).await;
    s.hears(said("Oui, supprime-le.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_question_only_shown_opens_a_window_too() {
    let s = Asked::start(false).await;
    assert_eq!(s.voice.spoken(), []);
    after(59_000).await;
    s.hears(said("Oui, supprime-le.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_yes_started_as_the_question_ends_answers_its_card() {
    // The voice reports the user's words once the question is over.
    let mut s = Asked::start(true).await;
    s.sounds(500).await;
    s.hears(VoiceEvent::SpeechStart).await;
    s.is_silent().await;
    s.hears(VoiceEvent::BargeIn).await;
    s.hears(said_at("Oui, d'accord.", 600)).await;
    s.accepted();
    let turn_id = s.turn_id.clone();
    assert!(!ended(&s.seen(), &turn_id));
}

#[tokio::test(start_paused = true)]
async fn other_words_over_the_question_end_the_turn_and_accept_nothing() {
    for words in [
        "Stop.",
        "Non attends, quelle heure est-il ?",
        // A request of its own, never an answer.
        "Et supprime aussi le fichier photo.png.",
    ] {
        let mut s = Asked::start(true).await;
        s.sounds(500).await;
        s.hears(VoiceEvent::BargeIn).await;
        s.hears(said(words, Lang::Fr)).await;
        assert_eq!(s.cards.decided(), [], "{words}");
        let turn_id = s.turn_id.clone();
        let seen = s.seen();
        assert!(ended(&seen, &turn_id), "{words}: {seen:?}");
        let asked = seen.iter().any(|envelope| {
            matches!(&envelope.event, Event::TurnStarted { input: UserInput::Voice { text, .. }, .. } if text == words)
        });
        assert_eq!(asked, words != "Stop.", "{words}");
    }
}

#[tokio::test(start_paused = true)]
async fn the_name_alone_leaves_the_card_waiting_for_its_answer() {
    let mut s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    after(50_000).await;
    s.hears(VoiceEvent::Wake).await;
    s.hears(said("Jarvis.", Lang::Fr)).await;
    assert_eq!(s.cards.decided(), []);
    let turn_id = s.turn_id.clone();
    assert!(!ended(&s.seen(), &turn_id), "the card still waits");
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn the_question_is_the_first_word_heard_of_its_turn() {
    let mut s = Asked::start(true).await;
    s.seen();
    s.sounds(500).await;
    let first = s
        .seen()
        .into_iter()
        .find(|envelope| matches!(envelope.event, Event::TurnFirstWord { .. }))
        .expect("the first word is measured");
    assert_eq!(first.turn_id, Some(s.turn_id.clone()));
}

#[tokio::test(start_paused = true)]
async fn the_last_request_without_the_name_has_its_card_answered_too() {
    // An answer to it opens no window: only its question does.
    let s = Asked::after_requests(3, true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Il fait beau à Paris aujourd'hui.", Lang::Fr))
        .await;
    assert_eq!(s.cards.decided(), []);
    s.hears(said("Euh, oui, supprime-le.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_command_that_answers_nothing_leaves_the_last_request_its_window() {
    // Past the requests heard without the name, one that is heard closes
    // the window: « merci » over a card must not.
    let s = Asked::after_requests(3, true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Merci.", Lang::Fr)).await;
    assert_eq!(s.cards.decided(), []);
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn the_push_to_talk_key_keeps_its_window_over_a_question() {
    // Its request is as long as a flow of speech, which a question's window
    // does not hear.
    let request = "le lait et le pain, ".repeat(15);
    for clicked in [false, true] {
        let mut s = Asked::start(true).await;
        s.sounds(500).await;
        s.takes(Command::VoicePtt { pressed: true }).await;
        s.is_silent().await;
        if clicked {
            s.closes().await;
        }
        s.hears(said(&request, Lang::Fr)).await;
        let turn_id = s.turn_id.clone();
        assert!(ended(&s.seen(), &turn_id), "clicked: {clicked}");
    }
}

#[tokio::test(start_paused = true)]
async fn one_word_said_as_jarvis_still_asked_is_his_echo() {
    // The voice judges it once he is silent: only its time tells.
    let mut s = Asked::start(true).await;
    s.sounds(500).await;
    s.clock.advance(3_000);
    s.is_silent().await;
    s.hears(said_at("Ouais.", 2_900)).await;
    assert_eq!(s.cards.decided(), []);
    let turn_id = s.turn_id.clone();
    assert!(!ended(&s.seen(), &turn_id), "the card still waits");
    s.hears(said_at("Oui.", 3_300)).await;
    s.accepted();

    // With a word that he did not say, it is the user's.
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.clock.advance(3_000);
    s.is_silent().await;
    s.hears(said_at("Oui, vas-y.", 2_900)).await;
    s.accepted();
    assert_eq!(*s.cards.heard.lock(), [], "not heard to its end");
}
