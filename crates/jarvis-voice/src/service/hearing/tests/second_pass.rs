//! The second pass of the medium and heavy recognition models (ADR-0100):
//! what it writes, and when it is asked.

use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::{Lang, TurnId};

use super::{Rig, rig, rig_again, texts};
use crate::stt::{ScriptedStt, ScriptedUtterance};

/// A rig saying `text`, whose second pass writes `again`.
fn two_pass(text: &str, again: &'static str) -> Rig {
    let utterance = ScriptedUtterance {
        text: text.to_owned(),
        lang: Some(Lang::Fr),
        silence_before: Duration::from_millis(1_300),
    };
    let stt = ScriptedStt::new(
        vec![utterance],
        Duration::from_millis(200),
        Duration::from_secs(30),
    );
    rig_again(stt, Some(again))
}

#[test]
fn the_second_pass_writes_a_request_and_a_short_answer() {
    let mut rig = two_pass(
        "je voudrais la mais de demain",
        "Je voudrais la météo de demain.",
    );
    assert_eq!(
        texts(&rig.utterance(true)),
        ["final: Je voudrais la météo de demain."]
    );
    for (heard, again) in [("oui", "Oui."), ("non merci", "Non, merci.")] {
        let mut rig = two_pass(heard, again);
        assert_eq!(texts(&rig.utterance(true)), [format!("final: {again}")]);
        assert_eq!(rig.asked.load(Ordering::SeqCst), 1, "{heard}");
    }
}

#[test]
fn a_second_pass_with_no_word_leaves_the_stream_s_text() {
    let mut absent = rig("oui", Lang::Fr);
    assert_eq!(texts(&absent.utterance(true)), ["final: oui"]);
    assert_eq!(absent.asked.load(Ordering::SeqCst), 1);
    for again in ["", "…"] {
        let mut rig = two_pass("oui", again);
        assert_eq!(texts(&rig.utterance(true)), ["final: oui"], "{again}");
        assert_eq!(rig.asked.load(Ordering::SeqCst), 1, "{again}");
    }
}

/// Past [`SECOND_PASS_LONGEST`](super::super::whole::SECOND_PASS_LONGEST) the
/// second pass would hold the listening thread: the stream's text goes.
#[test]
fn a_long_request_does_not_wait_for_the_second_pass() {
    let mut rig = two_pass("raconte moi une histoire", "Autre chose.");
    let mut events = rig.read(2_000, false, true);
    events.extend(rig.read(9_000, true, true));
    events.extend(rig.read(3_000, false, true));
    assert_eq!(texts(&events), ["final: raconte moi une histoire"]);
    assert_eq!(rig.asked.load(Ordering::SeqCst), 0);
}

#[test]
fn at_rest_the_second_pass_writes_a_named_request_and_hears_nothing_else() {
    let mut rig = two_pass(
        "Jarvis, quelle heure est-il ?",
        "Jarvis, quelle heure est-il, s'il te plaît ?",
    );
    rig.names = true;
    assert_eq!(
        texts(&rig.utterance(false)),
        [
            "Wake",
            "final: Jarvis, quelle heure est-il, s'il te plaît ?"
        ]
    );
    let mut rig = two_pass("il faut que tu apprennes", "Jarvis, apprends.");
    rig.names = true;
    assert_eq!(texts(&rig.utterance(false)), Vec::<String>::new());
    assert_eq!(rig.asked.load(Ordering::SeqCst), 0);
}

#[test]
fn at_rest_a_second_pass_that_drops_the_name_still_writes_the_request() {
    let mut rig = two_pass("Jarvis, quelle heure est-il ?", "Quelle heure est-il ?");
    rig.names = true;
    assert_eq!(
        texts(&rig.utterance(false)),
        ["Wake", "final: Quelle heure est-il ?"]
    );
    assert_eq!(rig.asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_mention_in_a_conversation_is_a_wake_too() {
    let mut rig = two_pass("Jarvis a dit non", "Jarvis a dit non.");
    rig.names = true;
    assert_eq!(
        texts(&rig.utterance(true)),
        ["Wake", "final: Jarvis a dit non."]
    );
}

/// A stop is obeyed on the stream's text, in a conversation and at rest.
#[test]
fn a_stop_never_waits_for_the_second_pass() {
    for text in ["Stop", "Jarvis, stop, stop", "Euh, stop", "Jarvis, stop, um"] {
        let mut rig = two_pass(text, "autre chose");
        assert_eq!(texts(&rig.utterance(true)), [format!("final: {text}")]);
        assert_eq!(rig.asked.load(Ordering::SeqCst), 0, "{text}");
    }
    let mut rig = two_pass("Jarvis, stop, stop", "Jarvis, autre chose.");
    rig.names = true;
    assert_eq!(
        texts(&rig.utterance(false)),
        ["Wake", "final: Jarvis, stop, stop"]
    );
    assert_eq!(rig.asked.load(Ordering::SeqCst), 0);
}

/// The name alone is no stop.
#[test]
fn the_name_said_alone_is_read_again() {
    let mut rig = two_pass("Jarvis, Jarvis, Jarvis", "Jarvis, Jarvis, Jarvis.");
    assert_eq!(
        texts(&rig.utterance(true)),
        ["final: Jarvis, Jarvis, Jarvis."]
    );
    assert_eq!(rig.asked.load(Ordering::SeqCst), 1);
}

#[test]
fn a_request_that_starts_like_a_stop_is_read_again() {
    let mut rig = two_pass(
        "Arrête le minuteur de dix minutes",
        "Arrête le minuteur de dix minutes.",
    );
    assert_eq!(
        texts(&rig.utterance(true)),
        ["final: Arrête le minuteur de dix minutes."]
    );
    assert_eq!(rig.asked.load(Ordering::SeqCst), 1);
}

/// The second pass reads the whole audio, Jarvis's words with the user's:
/// « oui, supprime-le » would no longer answer the card.
#[test]
fn a_request_with_jarvis_s_echo_taken_out_is_not_read_again() {
    for (heard, requests, sent) in [
        (
            "oui supprime le fichier il fera beau demain matin",
            true,
            vec!["final: oui supprime le fichier"],
        ),
        (
            "Jarvis, quelle heure est-il ? il fera beau demain matin",
            false,
            vec!["Wake", "final: Jarvis, quelle heure est-il ?"],
        ),
    ] {
        let mut rig = two_pass(heard, "Jarvis, il fera beau demain matin.");
        rig.names = !requests;
        let turn = TurnId::new("t1");
        let said = "Il fera beau demain matin.";
        rig.hearing.said(&turn, said, Lang::Fr, rig.now);
        rig.hearing.sounds(turn.clone(), rig.now);
        rig.hearing.silent(&turn, rig.now);
        assert_eq!(texts(&rig.utterance(requests)), sent);
        assert_eq!(rig.asked.load(Ordering::SeqCst), 0, "{heard}");
    }
}
