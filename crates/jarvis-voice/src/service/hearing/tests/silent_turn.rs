//! A stop said while Jarvis is silent and a turn thinks.

use std::time::Duration;

use jarvis_protocol::{Lang, TurnId, VoiceEvent};

use super::{Rig, T0, rig, rig_of, texts};
use crate::stt::{ScriptedStt, ScriptedUtterance};

/// The turns a stop was told for.
fn stops(events: &[VoiceEvent]) -> Vec<TurnId> {
    events
        .iter()
        .filter_map(|event| match event {
            VoiceEvent::StopHeard { turn_id, .. } => Some(turn_id.clone()),
            _ => None,
        })
        .collect()
}

/// `text` said once while the turn `t1` runs.
fn over_a_turn(text: &str) -> (Rig, Vec<VoiceEvent>) {
    let mut rig = rig(text, Lang::Fr);
    rig.hearing.turn_started(TurnId::new("t1"));
    let events = rig.utterance(true);
    (rig, events)
}

#[test]
fn a_stop_that_opens_a_sentence_is_told_once_before_its_transcript() {
    for text in ["stop", "stop le minuteur", "Jarvis, stop le minuteur"] {
        let (_, events) = over_a_turn(text);
        assert_eq!(stops(&events), [TurnId::new("t1")], "{text}");
        let told = events
            .iter()
            .position(|event| matches!(event, VoiceEvent::StopHeard { .. }));
        let heard = events
            .iter()
            .position(|event| matches!(event, VoiceEvent::Final { .. }));
        assert!(told < heard, "{text}: {events:?}");
    }
    for text in [
        "arrête le minuteur",
        "tais-toi maintenant",
        "Jarvis, attends",
    ] {
        let (_, events) = over_a_turn(text);
        assert_eq!(stops(&events), [], "{text}");
    }
}

#[test]
fn a_stop_told_carries_the_start_of_its_speech() {
    let (_, events) = over_a_turn("stop le minuteur");
    let starts: Vec<u64> = events
        .iter()
        .filter_map(|event| match event {
            VoiceEvent::StopHeard {
                speech_start_ms, ..
            } => Some(T0 - speech_start_ms.get()),
            _ => None,
        })
        .collect();
    // Told on the block that wrote the first word, 100 ms into the recognizer's
    // audio: the speech began 250 ms, the detector's start delay, before it
    // was noticed, so 300 to 400 ms before that block's end.
    assert!(
        matches!(starts.as_slice(), [before] if (300..400).contains(before)),
        "{starts:?}"
    );
}

#[test]
fn a_last_word_that_may_be_half_of_another_waits_for_the_transcript() {
    for text in ["stopp", "Jarvis, attends"] {
        let (_, events) = over_a_turn(text);
        assert_eq!(stops(&events), [], "{text}");
    }
}

#[test]
fn a_stop_in_the_middle_of_a_sentence_is_not_told() {
    let (_, events) = over_a_turn("il faut que ça stop");
    assert_eq!(stops(&events), []);
    assert_eq!(texts(&events), ["final: il faut que ça stop"]);
}

#[test]
fn a_stop_with_no_turn_or_a_turn_over_is_not_told() {
    let mut idle = rig("stop", Lang::Fr);
    assert_eq!(stops(&idle.utterance(true)), []);

    let mut over = rig("stop", Lang::Fr);
    let turn = TurnId::new("t1");
    over.hearing.turn_started(turn.clone());
    over.hearing.turn_ended(&turn, over.now);
    assert_eq!(stops(&over.utterance(true)), []);
}

#[test]
fn a_stop_begun_before_the_turn_started_is_not_told_for_it() {
    let mut rig = rig("stop le minuteur", Lang::Fr);
    assert_eq!(rig.read(2_000, false, true), []);
    let mut events = rig.block(&[(32, true)], true);
    rig.hearing.turn_started(TurnId::new("t1"));
    events.extend(rig.read(1_000, true, true));
    events.extend(rig.read(3_000, false, true));
    assert_eq!(stops(&events), [], "{events:?}");
}

#[test]
fn a_stop_out_of_a_conversation_or_over_jarvis_is_not_told() {
    let mut closed = rig("stop", Lang::Fr);
    closed.names = true;
    closed.hearing.turn_started(TurnId::new("t1"));
    assert_eq!(stops(&closed.utterance(false)), []);

    // Over his voice, the barge-in cuts.
    let mut sounding = rig("stop", Lang::Fr);
    let turn = TurnId::new("t1");
    sounding.hearing.turn_started(turn.clone());
    sounding
        .hearing
        .said(&turn, "Il fera beau.", Lang::Fr, sounding.now);
    sounding.hearing.sounds(turn, sounding.now);
    let events = sounding.utterance(true);
    assert_eq!(stops(&events), []);
    assert!(events.contains(&VoiceEvent::BargeIn), "{events:?}");
}

#[test]
fn the_utterance_after_a_request_is_heard_over_the_turn_the_request_started() {
    let utterance = |text: &str, before_ms| ScriptedUtterance {
        text: text.to_owned(),
        lang: Some(Lang::Fr),
        silence_before: Duration::from_millis(before_ms),
    };
    // The second is scripted past the silence still read after the first, so
    // its words come with its own speech.
    let mut rig = rig_of(ScriptedStt::new(
        vec![utterance("résume le mail", 1_300), utterance("stop", 2_800)],
        Duration::from_millis(200),
        Duration::from_millis(600),
    ));
    let first = rig.utterance(true);
    assert_eq!(texts(&first), ["final: résume le mail"]);
    rig.hearing.turn_started(TurnId::new("t2"));
    let mut second = rig.read(2_000, false, true);
    second.extend(rig.read(2_400, true, true));
    second.extend(rig.read(3_000, false, true));
    assert_eq!(stops(&second), [TurnId::new("t2")], "{second:?}");
}
