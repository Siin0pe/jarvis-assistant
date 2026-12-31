//! Jarvis's name at rest and in a conversation (ADR-0080): what wakes him,
//! what opens nothing.

use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::{Lang, TurnId};

use super::{Rig, SPOKEN_MS, rig, rig_of, speech_ms, texts};
use crate::stt::{ScriptedStt, ScriptedUtterance};

/// A rig at rest whose name is listened for (ADR-0080).
fn at_rest(text: &str) -> Rig {
    let mut rig = rig(text, Lang::Fr);
    rig.names = true;
    rig
}

#[test]
fn the_name_at_rest_sends_the_wake_then_the_whole_sentence() {
    let mut rig = at_rest("Jarvis, quelle heure est-il ?");
    let events = rig.utterance(false);
    assert_eq!(
        texts(&events),
        ["Wake", "final: Jarvis, quelle heure est-il ?"]
    );
    assert_eq!(speech_ms(&events), [Some(SPOKEN_MS)]);
}

#[test]
fn the_name_anywhere_in_a_sentence_wakes_jarvis() {
    for text in [
        "Tu en penses quoi, Jarvis ?",
        "Jarvis quelle heure est-il",
        "Jarvis a dit qu'il pleuvrait",
    ] {
        let mut rig = at_rest(text);
        assert_eq!(
            texts(&rig.utterance(false)),
            ["Wake".to_owned(), format!("final: {text}")]
        );
    }
}

#[test]
fn a_name_heard_with_another_first_sound_opens_nothing() {
    // « Jarvis, quelle heure est-il » as a recognizer may write it.
    let mut rig = at_rest("Travis, qu'elle aurait-il");
    assert_eq!(rig.utterance(false), []);
}

#[test]
fn the_name_alone_at_rest_is_a_request_too() {
    let mut rig = at_rest("Jarvis.");
    assert_eq!(texts(&rig.utterance(false)), ["Wake", "final: Jarvis."]);
}

#[test]
fn a_sentence_without_the_name_at_rest_opens_nothing() {
    // « J'arrive » is a French sentence, never the name.
    for text in ["J'arrive dans cinq minutes.", "Il fait beau aujourd'hui."] {
        let mut rig = at_rest(text);
        assert_eq!(rig.utterance(false), [], "{text}");
        // Transcribed to be read, then forgotten.
        assert!(rig.accepted.load(Ordering::SeqCst) > 0, "{text}");
    }
}

#[test]
fn at_rest_with_the_name_not_listened_for_nothing_is_transcribed() {
    let mut rig = rig("Jarvis, quelle heure est-il ?", Lang::Fr);
    assert_eq!(rig.utterance(false), []);
    assert_eq!(rig.accepted.load(Ordering::SeqCst), 0);
}

#[test]
fn jarvis_s_own_name_heard_back_at_rest_wakes_him() {
    // No text echo filter: his own words that say the name wake him, and
    // arrive as the request (known loss of removing the echo filter).
    let mut rig = at_rest("Jarvis, à ton service");
    let turn = TurnId::new("t1");
    rig.hearing.said(&turn);
    rig.hearing.sounds(turn);
    assert_eq!(
        texts(&rig.utterance(false)),
        ["Wake", "final: Jarvis, à ton service"]
    );
}

#[test]
fn a_call_whose_whole_speech_comes_in_one_long_block_is_still_heard() {
    // After a stall one block holds the whole utterance, longer than the
    // silence after which the recognizer stops being fed (about 2.9 s): its
    // speech is not counted as that silence.
    let mut rig = at_rest("Jarvis, quelle heure est-il ?");
    let mut events = rig.block(&[(2_000, false), (3_000, true), (512, false)], false);
    events.extend(rig.read(3_000, false, false));
    assert_eq!(
        texts(&events),
        ["Wake", "final: Jarvis, quelle heure est-il ?"]
    );
}

#[test]
fn talk_without_the_name_then_the_name_wakes_once() {
    let utterance = |text: &str, silence_before_ms: u64| ScriptedUtterance {
        text: text.to_owned(),
        lang: Some(Lang::Fr),
        silence_before: Duration::from_millis(silence_before_ms),
    };
    // The call's words come after more audio than the silence fed after the
    // first utterance (about 3 s), so they are said in its own speech.
    let mut rig = rig_of(ScriptedStt::new(
        vec![
            utterance("On mange à quelle heure ce soir ?", 1_300),
            utterance("Jarvis, musique.", 4_000),
        ],
        Duration::from_millis(200),
        Duration::from_secs(30),
    ));
    rig.names = true;
    let mut events = rig.utterance(false);
    assert_eq!(texts(&events), Vec::<String>::new());
    events.extend(rig.read(2_000, false, false));
    events.extend(rig.read(5_000, true, false));
    events.extend(rig.read(3_000, false, false));
    assert_eq!(texts(&events), ["Wake", "final: Jarvis, musique."]);
}

#[test]
fn a_call_in_a_conversation_is_a_wake_and_the_whole_request() {
    // the window opens again.
    let mut rig = at_rest("Jarvis, et demain ?");
    assert_eq!(
        texts(&rig.utterance(true)),
        ["Wake", "final: Jarvis, et demain ?"]
    );
}

/// A rig at rest whose stream gives no text, and whose short take reads
/// `heard`.
fn at_rest_short(heard: &str) -> Rig {
    let mut rig = rig_of(
        ScriptedStt::new(
            Vec::new(),
            Duration::from_millis(200),
            Duration::from_secs(30),
        )
        .hearing_short(&[heard]),
    );
    rig.names = true;
    rig
}

#[test]
fn the_name_said_alone_with_no_text_from_the_stream_wakes_jarvis() {
    let mut rig = at_rest_short("Jarvis, Jarvis");
    let mut events = rig.read(2_000, false, false);
    events.extend(rig.read(600, true, false));
    events.extend(rig.read(6_000, false, false));
    assert_eq!(texts(&events), ["Wake", "final: Jarvis"]);
}

#[test]
fn another_short_word_at_rest_with_no_text_wakes_nothing() {
    let mut rig = at_rest_short("Charles, Charles");
    let mut events = rig.read(2_000, false, false);
    events.extend(rig.read(600, true, false));
    events.extend(rig.read(6_000, false, false));
    assert_eq!(events, []);
}
