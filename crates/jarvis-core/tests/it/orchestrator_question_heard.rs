//! Whether the user heard a card's question to its end (ADR-0106), and what
//! cuts it or comes before it (ADR-0157).

use crate::support::asked;
use crate::support::orchestrator as support;
use crate::support::time;

use asked::{Asked, ended, plan, said_around, said_at, said_during, said_earlier};
use jarvis_protocol::{
    Command, CoreSettings, EngineEvent, Event, EventEnvelope, Lang, Timestamp, TurnId, VoiceEvent,
    VoiceLink,
};
use support::{NOW_MS, said};
use time::after;

#[tokio::test(start_paused = true)]
async fn only_a_question_said_whole_counts_as_heard() {
    // After text from outside, the card asks for it (ADR-0106).
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
    assert_eq!(*s.cards.heard.lock(), [plan().id]);

    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.hears(VoiceEvent::BargeIn).await;
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
    assert_eq!(*s.cards.heard.lock(), []);

    // The voice stops itself before the core reads the cut (ADR-0043): its
    // end follows at once, and is not the question's.
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.hears(VoiceEvent::BargeIn).await;
    s.is_silent().await;
    s.hears(said("Oui, vas-y.", Lang::Fr)).await;
    s.accepted();
    assert_eq!(*s.cards.heard.lock(), []);

    // Words over it that the voice did not take for a cut, then none heard.
    for sounding in [true, false] {
        let s = Asked::start(true).await;
        if sounding {
            s.sounds(500).await;
        }
        s.hears(said("Oui, vas-y.", Lang::Fr)).await;
        s.accepted();
        assert_eq!(*s.cards.heard.lock(), [], "sounding: {sounding}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_question_that_never_sounded_opens_a_window_and_was_not_heard() {
    let mut s = Asked::start(true).await;
    // The window the wake opened (8 s) is closed.
    after(10_000).await;
    s.seen();
    let turn_id = s.question();
    s.hears(VoiceEvent::TtsSilent { turn_id }).await;
    let released =
        |envelope: &EventEnvelope| matches!(envelope.event, Event::SpeechSentence { .. });
    assert!(!s.seen().iter().any(released), "it is not the answer");
    after(9_000).await;
    s.hears(said("Oui, supprime-le.", Lang::Fr)).await;
    s.accepted();
    assert_eq!(*s.cards.heard.lock(), []);
}

#[tokio::test(start_paused = true)]
async fn a_question_silenced_by_a_command_was_not_heard() {
    let muted = Asked::start(true).await.orchestrator.settings();
    let muted = Box::new(CoreSettings {
        voice_output: false,
        ..muted
    });
    for silence in [
        Command::SettingsUpdate { settings: muted },
        Command::ListenWake,
        Command::SpeechStop,
        Command::VoiceOutput { enabled: false },
    ] {
        let s = Asked::start(true).await;
        s.sounds(500).await;
        s.takes(silence.clone()).await;
        s.is_silent().await;
        s.hears(said("Oui.", Lang::Fr)).await;
        s.accepted();
        assert_eq!(*s.cards.heard.lock(), [], "{silence:?}");
    }
}

#[tokio::test(start_paused = true)]
async fn an_echo_whose_transcript_comes_after_the_question_stopped_accepts_nothing() {
    for (silence, sound) in [
        (Some(Command::ListenWake), true),
        (Some(Command::SpeechStop), true),
        (Some(Command::VoiceOutput { enabled: false }), true),
        (None, false),
    ] {
        let s = Asked::start(true).await;
        s.sounds(500).await;
        s.clock.advance(1_000);
        if let Some(command) = silence.clone() {
            s.takes(command).await;
        }
        if sound {
            s.is_silent().await;
        } else {
            let turn_id = s.question();
            s.hears(VoiceEvent::TtsSilent { turn_id }).await;
        }
        s.hears(said_at("Oui.", 900)).await;
        assert_eq!(s.cards.decided(), [], "{silence:?}");
        // With no question said, his last words are any of the turn's: one
        // misheard may ring as « oui » after them.
        let rings_until = if sound { 1_000 } else { 1_500 };
        s.hears(said_at("Oui.", rings_until - 1)).await;
        assert_eq!(s.cards.decided(), [], "{silence:?}");
        s.hears(said_at("Oui.", rings_until)).await;
        s.accepted();
    }

    // Words over his voice cut it, his echo or the user's: one new word
    // is not enough, a second is.
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.clock.advance(1_000);
    s.hears(VoiceEvent::BargeIn).await;
    s.hears(said_at("Confirme.", 900)).await;
    // The word that cut him, his own misheard, sounds a little longer.
    let at = |ms| Timestamp::new(NOW_MS + ms);
    s.hears(said_during("Ok.", at(800)..at(1_100))).await;
    s.hears(said_at("Ouais.", 900)).await;
    s.hears(said_at("Euh, oui.", 900)).await;
    s.hears(said_at("D'accord.", 900)).await;
    s.hears(said_at("Supprime-le.", 1_400)).await;
    s.hears(said_at("Bien sûr, oui.", 900)).await;
    s.hears(said_at("Oui, fais-le.", 1_400)).await;
    assert_eq!(s.cards.decided(), []);
    s.hears(said_at("Oui, supprime-le.", 900)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn the_end_of_his_question_misheard_accepts_nothing() {
    // « … Louis, je le fais ? » heard « Oui, fais-le »: judged once he is
    // silent, it ends with his voice or rings after it.
    for end_ms in [900, 1_000, 1_499] {
        let mut s = Asked::start(true).await;
        s.sounds(500).await;
        s.clock.advance(1_000);
        s.is_silent().await;
        s.hears(said_at("Oui, fais-le.", end_ms)).await;
        assert_eq!(s.cards.decided(), [], "{end_ms}");
        let turn_id = s.turn_id.clone();
        let seen = s.seen();
        assert!(!ended(&seen, &turn_id), "{end_ms}: the card waits");
        assert!(
            seen.iter()
                .any(|envelope| matches!(&envelope.event, Event::Notice { notice } if notice.text.contains("pas compris"))),
            "{end_ms}: the user knows"
        );
        s.hears(said_at("Oui, fais-le.", 1_500)).await;
        s.accepted();
    }
}

/// The voice takes « je le fais » out of « Vas-y, je le fais », what the
/// microphone keeps of « … Vassy, je le fais ? »: only its start tells.
#[tokio::test(start_paused = true)]
async fn an_answer_begun_on_his_voice_may_lack_his_words() {
    let at = |ms| Timestamp::new(NOW_MS + ms);
    for words in ["Vas-y.", "D'accord.", "Euh, oui."] {
        let s = Asked::start(true).await;
        s.sounds(500).await;
        s.clock.advance(1_000);
        s.is_silent().await;
        s.hears(said_during(words, at(800)..at(1_200))).await;
        assert_eq!(s.cards.decided(), [], "{words}");
        // Begun once he is silent, it is the user's.
        s.hears(said_during(words, at(1_000)..at(1_300))).await;
        s.accepted();
    }
    // One word left of such a text is never his: a quick « oui » counts.
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.clock.advance(1_000);
    s.is_silent().await;
    s.hears(said_during("Oui.", at(800)..at(1_200))).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_yes_alone_before_the_question_sounds_accepts_nothing() {
    // The turn's earlier words may be heard back meanwhile.
    let s = Asked::start(true).await;
    s.hears(said("Oui.", Lang::Fr)).await;
    assert_eq!(s.cards.decided(), []);
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_wake_over_the_question_keeps_its_own_window() {
    let mut s = Asked::start(true).await;
    s.sounds(500).await;
    s.takes(Command::ListenWake).await;
    // The end of what the wake cut comes after it.
    s.is_silent().await;
    // As long as a flow of speech, which only a wake's window hears.
    let request = "le lait et le pain, ".repeat(15);
    s.hears(said(&request, Lang::Fr)).await;
    let turn_id = s.turn_id.clone();
    assert!(ended(&s.seen(), &turn_id), "the request is heard");
    assert_eq!(s.cards.decided(), []);
}

#[tokio::test(start_paused = true)]
async fn a_yes_said_before_the_card_opened_is_for_another_one() {
    for words in ["Oui !", "Oui, supprime-le."] {
        let mut s = Asked::start(true).await;
        s.hears(said_earlier(words)).await;
        assert_eq!(s.cards.decided(), [], "{words}");
        let turn_id = s.turn_id.clone();
        assert!(!ended(&s.seen(), &turn_id), "{words}: the card still waits");
        s.sounds(500).await;
        s.is_silent().await;
        s.hears(said("Oui.", Lang::Fr)).await;
        s.accepted();
    }
    // A refusal is taken whenever it was said.
    let s = Asked::start(true).await;
    s.hears(said_earlier("Non.")).await;
    s.refused("Non.");
}

#[tokio::test(start_paused = true)]
async fn a_yes_begun_before_the_card_opened_does_not_accept_it() {
    for voice_output in [false, true] {
        for words in ["Oui.", "Oui, vas-y.", "Oui, supprime-le."] {
            let mut s = Asked::start(voice_output).await;
            s.hears(said_around(words)).await;
            assert_eq!(s.cards.decided(), [], "{words}");
            let turn_id = s.turn_id.clone();
            let seen = s.seen();
            assert!(!ended(&seen, &turn_id), "{words}: the card still waits");
            let told = |envelope: &EventEnvelope| matches!(&envelope.event, Event::Notice { notice } if notice.text.contains("pas compris"));
            assert!(seen.iter().any(told), "{words}: {seen:?}");
            s.hears(said_at("Oui, vas-y.", 2_000)).await;
            s.accepted();
        }
    }
    // A refusal is taken whenever it began.
    let s = Asked::start(false).await;
    s.hears(said_around("Non.")).await;
    s.refused("Non.");
}

#[tokio::test(start_paused = true)]
async fn another_step_begun_before_the_card_is_a_request() {
    let mut s = Asked::start(false).await;
    *s.cards.another_step.lock() = true;
    s.hears(said_around("Oui, annule-le.")).await;
    assert_eq!(s.cards.decided(), []);
    let turn_id = s.turn_id.clone();
    assert!(ended(&s.seen(), &turn_id), "the model reads it");
}

#[tokio::test(start_paused = true)]
async fn a_yes_after_the_echo_of_his_voice_answers_the_card() {
    // The microphone heard his first words, then the user's: when theirs
    // began is not known.
    let s = Asked::start(true).await;
    s.hears(VoiceEvent::Final {
        text: "Oui, vas-y.".into(),
        lang: Lang::Fr,
        speech_start_ms: None,
        speech_end_ms: Timestamp::new(NOW_MS + 1),
    })
    .await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_yes_begun_before_the_next_card_does_not_accept_it() {
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.closes().await;
    s.clock.advance(5_000);
    s.asks_again().await;
    s.hears(VoiceEvent::BargeIn).await;
    let around = Timestamp::new(NOW_MS + 4_999)..Timestamp::new(NOW_MS + 5_001);
    s.hears(said_during("Oui, vas-y.", around)).await;
    assert_eq!(s.cards.decided(), []);
    s.hears(said_at("Oui, vas-y.", 6_000)).await;
    s.accepted();
}

#[tokio::test(start_paused = true)]
async fn a_remark_after_the_answer_leaves_the_approved_step_alone() {
    // The card is answered once its question is said.
    let mut s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.hears(said("Oui.", Lang::Fr)).await;
    s.accepted();
    s.closes().await;
    s.hears(said("On mange à quelle heure ?", Lang::Fr)).await;
    let turn_id = s.turn_id.clone();
    assert!(!ended(&s.seen(), &turn_id));

    // It is clicked while the question is said, whose end comes after.
    let mut s = Asked::start(true).await;
    s.sounds(9_000).await;
    s.closes().await;
    s.is_silent().await;
    s.hears(said("On mange à quelle heure ?", Lang::Fr)).await;
    let turn_id = s.turn_id.clone();
    assert!(!ended(&s.seen(), &turn_id));
    // « stop » still ends it.
    s.hears(said("Stop.", Lang::Fr)).await;
    assert!(ended(&s.seen(), &turn_id));
}

#[tokio::test(start_paused = true)]
async fn a_yes_with_no_card_seen_open_answers_none_that_opens_meanwhile() {
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    // The card opens as the answer is read: it is not in the list yet.
    s.cards.pending.lock().clear();
    s.hears(said("Oui, vas-y.", Lang::Fr)).await;
    assert_eq!(s.cards.decided(), []);
}

/// The voice refuses the question while the turn's words sound: it still
/// tells when they are over, and « oui » is no echo of them only then.
#[tokio::test(start_paused = true)]
async fn a_question_the_voice_refuses_waits_for_the_words_before_it() {
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.closes().await;
    s.voice.refuse_speech();
    // The card after the refused one is no better known to the voice.
    for now in [1_000, 2_000] {
        s.asks_again().await;
        let turn_id = s.voice.ended().pop().unwrap();
        assert_ne!(turn_id, s.question(), "the refused question has its end");
        // His words, heard as a yes, count as the user's: they cut him.
        s.clock.advance(1_000);
        s.hears(VoiceEvent::BargeIn).await;
        s.hears(said_at("Vas-y.", now - 100)).await;
        assert_eq!(s.cards.decided(), []);
        s.hears(VoiceEvent::TtsSilent { turn_id }).await;
        s.hears(said_at("Oui.", now + 499)).await;
        assert_eq!(s.cards.decided(), []);
    }
    s.hears(said_at("Oui, d'accord.", 2_500)).await;
    s.accepted();
}

/// No voice is left to tell the end of a refused question: the card still
/// takes its answer.
#[tokio::test(start_paused = true)]
async fn a_question_refused_by_a_voice_that_is_gone_is_answered() {
    let s = Asked::start(true).await;
    s.sounds(500).await;
    s.is_silent().await;
    s.closes().await;
    s.voice.refuse_speech();
    s.asks_again().await;
    s.hears(said_at("Oui.", 600)).await;
    s.accepted();
}

/// The card is clicked while the words before its question sound: their end
/// opens no window, as the turn goes on, and the HUD is told that he is
/// silent once the question is over.
#[tokio::test(start_paused = true)]
async fn words_ending_before_a_question_answered_open_no_window() {
    let mut s = Asked::start(true).await;
    // The window the wake opened (8 s) is closed.
    after(10_000).await;
    s.closes().await;
    let turn_id = s.turn_id.clone();
    let id = || turn_id.clone();
    s.hears(VoiceEvent::TtsStarted { turn_id: id() }).await;
    s.hears(VoiceEvent::TtsEnded { turn_id: id() }).await;
    assert!(!silent(&s.seen()), "he goes on with the question");
    let question = s.question();
    s.hears(VoiceEvent::TtsSilent { turn_id: question }).await;
    assert!(silent(&s.seen()));
    s.hears(said_at("Quelle heure est-il ?", 20_000)).await;
    assert!(!ended(&s.seen(), &turn_id));
}

/// The wake cuts the words before the question, which then makes no sound:
/// its window stays, for the card or for anything else.
#[tokio::test(start_paused = true)]
async fn a_wake_over_the_words_before_the_question_keeps_its_window() {
    let mut s = Asked::start(true).await;
    let turn_id = s.turn_id.clone();
    let id = || turn_id.clone();
    s.hears(VoiceEvent::TtsStarted { turn_id: id() }).await;
    s.takes(Command::ListenWake).await;
    s.hears(VoiceEvent::TtsEnded { turn_id: id() }).await;
    let question = s.question();
    s.hears(VoiceEvent::TtsSilent { turn_id: question }).await;
    let request = "le lait et le pain, ".repeat(15);
    s.hears(said(&request, Lang::Fr)).await;
    assert!(ended(&s.seen(), &turn_id), "the request is heard");
}

/// A cut question silences the turn it is of: its answer no longer waits for
/// the voice to show.
#[tokio::test(start_paused = true)]
async fn a_cut_question_shows_the_rest_of_the_answer() {
    let mut s = Asked::start(true).await;
    let question = s.question();
    s.engine
        .send(EngineEvent::TextDelta("Je regarde le dossier. Voi".into()));
    after(0).await;
    assert_eq!(s.voice.spoken().len(), 2, "the voice reads the answer");
    s.seen();
    s.hears(VoiceEvent::BargeIn).await;
    s.hears(VoiceEvent::TtsSilent { turn_id: question }).await;
    let turn_id = s.turn_id.clone();
    assert!(s.seen().iter().any(|envelope| {
        envelope.turn_id.as_ref() == Some(&turn_id)
            && envelope.event == Event::SpeechSentence { end: None }
    }));
}

/// A question whose end never comes, its voice gone, does not hide the end
/// of what is said later under another id (« répète »).
#[tokio::test(start_paused = true)]
async fn another_speech_ends_beside_a_question_without_an_end() {
    let mut s = Asked::start(true).await;
    let turn_id = TurnId::new("again");
    s.hears(VoiceEvent::TtsStarted {
        turn_id: turn_id.clone(),
    })
    .await;
    s.hears(VoiceEvent::TtsEnded { turn_id }).await;
    assert!(silent(&s.seen()));
}

/// A turn interrupted while its question waits: its task may only now hand
/// the question over, which the voice keeps silent (ADR-0165), and the end of
/// the turn's words is heard as one.
#[tokio::test(start_paused = true)]
async fn an_interrupted_turn_asks_nothing_more() {
    let mut s = Asked::start(true).await;
    let (turn_id, question) = (s.turn_id.clone(), s.question());
    s.hears(VoiceEvent::TtsStarted {
        turn_id: turn_id.clone(),
    })
    .await;
    s.orchestrator.interrupt(&turn_id).await.unwrap();
    let late = s.voice.speak("Je le fais ?".into(), question, Lang::Fr);
    late.await.unwrap();
    assert_eq!(s.voice.spoken().len(), 1);
    s.seen();
    s.hears(VoiceEvent::TtsEnded { turn_id }).await;
    assert!(silent(&s.seen()));
}

/// Whether the HUD was told that Jarvis is silent.
fn silent(events: &[EventEnvelope]) -> bool {
    events
        .iter()
        .any(|envelope| envelope.event == Event::SpeechState { speaking: false })
}
