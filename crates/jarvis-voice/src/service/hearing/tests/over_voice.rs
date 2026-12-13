//! Replays of the user speaking over Jarvis's voice, in an utterance that
//! began on his echo.

use jarvis_protocol::{Lang, TurnId, VoiceEvent};

use super::{Rig, rig, texts};

/// What Jarvis says in the replays of a voice over his own: the
/// recognizer hears his echo first, in the same utterance as the user's
/// words, as the detector hears what the echo canceller leaves of him.
const SAID: &str = "Demain il fera beau sur toute la région, avec un vent léger.";

/// A rig whose recognizer hears `text` while Jarvis says [`SAID`].
fn over_jarvis(text: &str) -> Rig {
    let mut rig = rig(text, Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing.said(&turn, SAID, Lang::Fr, rig.now);
    rig.hearing.sounds(turn, rig.now);
    rig
}

/// Reads 2 s of silence, then `speech_ms` of speech, in 32 ms blocks:
/// the events of each block, so a test tells when a barge-in came.
fn replay(rig: &mut Rig, speech_ms: u64, requests: bool) -> Vec<Vec<VoiceEvent>> {
    assert_eq!(rig.read(2_000, false, requests), []);
    (0..speech_ms / 32)
        .map(|_| rig.block(&[(32, true)], requests))
        .collect()
}

/// The block, counted from the speech's start, by which the recognizer
/// has written `words` words: the first 100 ms in, one more every 200 ms.
const fn by_word(words: usize) -> usize {
    (100 + (words - 1) * 200) / 32 + 1
}

#[test]
fn a_stop_said_after_jarvis_s_echo_cuts_him_with_its_first_word() {
    // Seven words of his echo, then « stop » in the same utterance.
    let mut rig = over_jarvis("demain il fera beau sur toute la stop");
    let blocks = replay(&mut rig, 2_000, false);
    let cut = blocks
        .iter()
        .position(|events| events.contains(&VoiceEvent::BargeIn));
    let cut = cut.expect("the stop cuts Jarvis");
    assert!(cut <= by_word(8) + 2, "cut at block {cut}");
    assert!(cut > by_word(6), "his echo alone cut him at block {cut}");
    let all: Vec<VoiceEvent> = blocks.into_iter().flatten().collect();
    assert_eq!(texts(&all), ["BargeIn"]);
}

#[test]
fn the_name_said_after_jarvis_s_echo_cuts_him_and_wakes_him_with_the_request() {
    let mut rig = over_jarvis("demain il fera beau sur toute la Jarvis, quelle heure est-il ?");
    rig.names = true;
    let blocks = replay(&mut rig, 3_000, false);
    let cut = blocks
        .iter()
        .position(|events| events.contains(&VoiceEvent::BargeIn))
        .expect("the name cuts Jarvis");
    assert!(cut <= by_word(8) + 2, "cut at block {cut}");
    let mut events: Vec<VoiceEvent> = blocks.into_iter().flatten().collect();
    events.extend(rig.read(3_000, false, false));
    // The request is the user's words, without his echo.
    assert_eq!(
        texts(&events),
        ["BargeIn", "Wake", "final: quelle heure est-il ?"]
    );
}

#[test]
fn a_request_said_after_jarvis_s_echo_in_a_conversation_is_the_user_s_words() {
    let mut rig = over_jarvis("demain il fera beau sur toute la attends quelle heure est-il ?");
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(
        texts(&events),
        ["BargeIn", "final: attends quelle heure est-il ?"]
    );
}

#[test]
fn a_word_of_jarvis_misheard_in_his_echo_neither_cuts_him_nor_asks_anything() {
    // « bo » for « beau », alone between his words.
    let mut rig = over_jarvis("demain il fera bo sur toute la région avec un vent léger");
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(events, []);
}

#[test]
fn jarvis_s_echo_ending_on_a_word_misheard_asks_nothing() {
    let mut rig = over_jarvis("demain il fera beau sur toute la rejoins");
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(events, []);
}
