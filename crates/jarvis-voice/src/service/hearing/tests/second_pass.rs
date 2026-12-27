//! The second pass of the medium and heavy recognition models (ADR-0100):
//! what it writes, and when it is asked.

use std::sync::atomic::Ordering;
use std::time::Duration;

use jarvis_protocol::Lang;

use super::{Rig, rig_again, texts};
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
fn the_second_pass_writes_a_request_and_a_short_answer_keeps_the_stream_s_text() {
    let mut rig = two_pass(
        "je voudrais la mais de demain",
        "Je voudrais la météo de demain.",
    );
    assert_eq!(
        texts(&rig.utterance(true)),
        ["final: Je voudrais la météo de demain."]
    );
    let mut rig = two_pass("oui merci", "Oui, merci.");
    assert_eq!(texts(&rig.utterance(true)), ["final: oui merci"]);
    assert_eq!(rig.asked.load(Ordering::SeqCst), 0);
}

#[test]
fn at_rest_the_second_pass_writes_a_call_s_request_and_hears_nothing_else() {
    let mut rig = two_pass(
        "Jarvis, quelle heure est-il ?",
        "Jarvis, quelle heure est-il, s'il te plaît ?",
    );
    rig.names = true;
    assert_eq!(
        texts(&rig.utterance(false)),
        ["Wake", "final: quelle heure est-il, s'il te plaît ?"]
    );
    let mut rig = two_pass("il faut que Jarvis apprenne", "Jarvis, apprends.");
    rig.names = true;
    assert_eq!(texts(&rig.utterance(false)), Vec::<String>::new());
    assert_eq!(rig.asked.load(Ordering::SeqCst), 0);
}

/// A stop is obeyed on the stream's text, in a conversation and in a call at
/// rest.
#[test]
fn a_stop_never_waits_for_the_second_pass() {
    for text in [
        "Stop, arrête-toi",
        "Jarvis, stop, tais-toi",
        "be quiet, stop it",
        "J'arvis, ça suffit",
    ] {
        let mut rig = two_pass(text, "autre chose");
        assert_eq!(texts(&rig.utterance(true)), [format!("final: {text}")]);
        assert_eq!(rig.asked.load(Ordering::SeqCst), 0, "{text}");
    }
    for text in ["Jarvis, stop, tais-toi", "OK Jarvis, stop, tais-toi"] {
        let mut rig = two_pass(text, "Jarvis, autre chose.");
        rig.names = true;
        assert_eq!(
            texts(&rig.utterance(false)),
            ["Wake", "final: stop, tais-toi"]
        );
        assert_eq!(rig.asked.load(Ordering::SeqCst), 0, "{text}");
    }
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
