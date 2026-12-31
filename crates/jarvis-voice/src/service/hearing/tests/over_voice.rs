//! Replays of a user speaking over Jarvis's voice: a transcript arrives
//! whole, without comparing its words with his; only a lone « oui » or
//! « non » while he speaks is still taken for his echo.

use jarvis_protocol::{Lang, TurnId, VoiceEvent};

use super::{Rig, SPOKEN_MS, partials, rig, speech_ms, texts};

/// A rig whose recognizer hears `text` while Jarvis's voice sounds.
fn over_jarvis(text: &str) -> Rig {
    let mut rig = rig(text, Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing.said(&turn);
    rig.hearing.sounds(turn);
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

#[test]
fn a_sentence_that_resembles_jarvis_s_arrives_whole_without_cutting_him() {
    // The whole of what Jarvis said is heard again: nothing is dropped and
    // he is not cut.
    let mut rig = over_jarvis("demain il fera beau sur toute la région");
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert!(!events.contains(&VoiceEvent::BargeIn), "{events:?}");
    assert_eq!(
        texts(&events),
        ["final: demain il fera beau sur toute la région"]
    );
}

#[test]
fn a_request_holding_jarvis_s_words_keeps_them_whole() {
    let mut rig = over_jarvis("attends demain il fera beau sur toute la région ?");
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(
        texts(&events),
        ["final: attends demain il fera beau sur toute la région ?"]
    );
}

#[test]
fn the_name_said_with_jarvis_s_echo_wakes_him_and_the_whole_text_is_the_request() {
    let mut rig = over_jarvis("demain il fera beau sur toute la Jarvis, quelle heure est-il ?");
    rig.names = true;
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, false)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, false));
    assert_eq!(
        texts(&events),
        [
            "Wake",
            "final: demain il fera beau sur toute la Jarvis, quelle heure est-il ?"
        ]
    );
}

#[test]
fn a_request_over_jarvis_s_echo_in_a_conversation_arrives_whole() {
    let mut rig = over_jarvis("demain il fera beau sur toute la attends quelle heure est-il ?");
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(
        texts(&events),
        ["final: demain il fera beau sur toute la attends quelle heure est-il ?"]
    );
}

#[test]
fn a_word_of_jarvis_misheard_arrives_whole() {
    // « bo » for « beau », alone between his words: no longer dropped.
    let mut rig = over_jarvis("demain il fera bo sur toute la région avec un vent léger");
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(
        texts(&events),
        ["final: demain il fera bo sur toute la région avec un vent léger"]
    );
}

#[test]
fn an_echo_residue_shows_in_the_partial_after_a_stop() {
    let mut rig = over_jarvis("stop demain il fera beau");
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 1_500, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert!(events.contains(&VoiceEvent::BargeIn), "{events:?}");
    let shown = partials(&events);
    assert!(
        shown
            .iter()
            .any(|text| text.contains("demain il fera beau")),
        "{shown:?}"
    );
    assert_eq!(
        texts(&events),
        ["BargeIn", "final: stop demain il fera beau"]
    );
}

#[test]
fn a_voice_over_jarvis_with_no_echo_tells_when_it_began() {
    let mut rig = over_jarvis("attends quelle heure est-il ?");
    let mut events = rig.read(2_000, false, true);
    events.extend(rig.read(1_000, true, true));
    events.extend(rig.read(3_000, false, true));
    assert_eq!(speech_ms(&events), [Some(SPOKEN_MS)]);
}

/// The turn ends without another word while its question sounds
/// (`tts.silent`): he speaks still.
#[test]
fn a_turn_over_during_its_question_leaves_him_speaking() {
    let mut rig = over_jarvis("oui");
    let (turn, asked) = (TurnId::new("t1"), TurnId::new("q1"));
    let asks = "Je vais supprimer le fichier, je le fais ?";
    rig.hearing.said(&asked);
    rig.hearing.turn_ended(&asked);
    rig.hearing.silent(&turn);
    rig.hearing.sounds(asked);
    rig.hearing.turn_ended(&turn);
    rig.hearing.silent(&turn);
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 512, true).into_iter().flatten().collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(events, [], "« oui » alone over his voice may be his");
}
