//! The lone short answers the voice keeps from reaching a card by echo:
//! « stop » alone is always the user's, « oui » and « non » alone are echo
//! while Jarvis speaks and the user's once he has finished.

use jarvis_protocol::TurnId;
use jarvis_voice::{EchoFilter, Heard};

fn speaking() -> (EchoFilter, TurnId) {
    let mut filter = EchoFilter::new();
    let turn = TurnId::new("a");
    filter.said(&turn);
    (filter, turn)
}

#[test]
fn stop_alone_is_always_kept() {
    let (filter, _) = speaking();
    for text in ["stop", "Stop !", "STOP.", " stop "] {
        assert_eq!(filter.judge(text), Heard::User, "{text:?}");
    }
}

#[test]
fn yes_or_no_alone_counts_only_once_jarvis_has_finished() {
    let (mut filter, turn) = speaking();
    for text in ["oui", "Non.", "yes", "no"] {
        assert_eq!(filter.judge(text), Heard::Echo, "{text:?}");
    }
    filter.stopped(&turn);
    for text in ["oui", "Non.", "yes", "no"] {
        assert_eq!(filter.judge(text), Heard::User, "{text:?}");
    }
    let quiet = EchoFilter::new();
    assert_eq!(quiet.judge("oui"), Heard::User);
}

#[test]
fn a_sentence_that_resembles_jarvis_s_is_the_users() {
    let (filter, _) = speaking();
    // No comparison with the words Jarvis says: any phrase of more than one
    // word is the user's, and a lone other word too.
    for text in [
        "il fait beau à paris",
        "demain à dix heures",
        "lundi",
        "oui oui",
    ] {
        assert_eq!(filter.judge(text), Heard::User, "{text:?}");
    }
}

#[test]
fn a_transcript_without_words_is_nothing() {
    let (filter, _) = speaking();
    assert_eq!(filter.judge(" … "), Heard::Nothing);
    assert_eq!(filter.judge(""), Heard::Nothing);
}
