//! Replays of the user speaking over Jarvis's voice, in an utterance that
//! began on his echo.

use std::time::Duration;

use jarvis_protocol::{Lang, TurnId, VoiceEvent};

use super::{Rig, SPOKEN_MS, rig, rig_of, speech_ms, texts};
use crate::stt::ScriptedStt;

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
    // The speech began on his echo: the user's start is not known.
    assert_eq!(speech_ms(&events), [None]);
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

#[test]
fn an_echo_told_once_jarvis_is_silent_hides_when_the_user_began() {
    // His voice ends before a word is written: only the whole text is
    // judged.
    let mut rig = over_jarvis("demain il fera beau attends quelle heure est-il ?");
    assert_eq!(rig.read(2_000, false, true), []);
    assert_eq!(rig.read(96, true, true), []);
    rig.hearing.silent(&TurnId::new("t1"), rig.now);
    let mut events = rig.read(3_000, true, true);
    events.extend(rig.read(3_000, false, true));
    assert_eq!(texts(&events), ["final: attends quelle heure est-il ?"]);
    assert_eq!(speech_ms(&events), [None]);
}

#[test]
fn a_voice_over_jarvis_with_no_echo_tells_when_it_began() {
    let mut rig = over_jarvis("attends quelle heure est-il ?");
    let mut events = rig.read(2_000, false, true);
    events.extend(rig.read(1_000, true, true));
    events.extend(rig.read(3_000, false, true));
    assert_eq!(speech_ms(&events), [Some(SPOKEN_MS)]);
}

/// Jarvis asks a card's question behind the turn's words, and an utterance
/// begun on his echo goes on over it: `ended` when the core had told the
/// turn's end first, so what follows is another answer.
fn stop_over_what_follows(ended: bool) -> Vec<String> {
    let mut rig = over_jarvis("demain il fera beau sur toute la stop");
    let (turn, next) = (TurnId::new("t1"), TurnId::new("q1"));
    if ended {
        rig.hearing.turn_ended(&turn, rig.now);
    }
    let asks = "Je vais supprimer le fichier, je le fais ?";
    rig.hearing.said(&next, asks, Lang::Fr, rig.now);
    rig.hearing.turn_ended(&next, rig.now);
    // Three words of his echo over the turn's own.
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 512, false).into_iter().flatten().collect();
    rig.hearing.silent(&turn, rig.now);
    rig.hearing.sounds(next, rig.now);
    events.extend(rig.read(1_500, true, false));
    texts(&events)
}

#[test]
fn a_stop_over_a_question_cuts_it_though_the_speech_began_on_the_words_before() {
    assert_eq!(stop_over_what_follows(false), ["BargeIn"]);
    assert_eq!(stop_over_what_follows(true), Vec::<String>::new());
}

/// The turn goes on as soon as its question ends, its card clicked meanwhile:
/// speech begun over one is over the other, and a second question too.
#[test]
fn a_stop_cuts_what_follows_a_question_in_the_same_turn() {
    for asks_again in [false, true] {
        let mut rig = over_jarvis("je vais supprimer le stop");
        let (turn, asked, next) = (TurnId::new("t1"), TurnId::new("q1"), TurnId::new("q2"));
        let ask = |rig: &mut Rig, id: &TurnId| {
            let text = "Je vais supprimer le fichier, je le fais ?";
            rig.hearing.said(id, text, Lang::Fr, rig.now);
            rig.hearing.turn_ended(id, rig.now);
        };
        ask(&mut rig, &asked);
        rig.hearing.silent(&turn, rig.now);
        rig.hearing.sounds(asked.clone(), rig.now);
        let mut events: Vec<VoiceEvent> =
            replay(&mut rig, 512, false).into_iter().flatten().collect();
        let after = if asks_again { next } else { turn };
        if asks_again {
            ask(&mut rig, &after);
        } else {
            (rig.hearing).said(&after, "C'est supprimé.", Lang::Fr, rig.now);
        }
        rig.hearing.silent(&asked, rig.now);
        rig.hearing.sounds(after, rig.now);
        events.extend(rig.read(1_000, true, false));
        assert_eq!(texts(&events), ["BargeIn"], "asks again: {asks_again}");
    }
}

/// The question is handed over while the first words of a long text sound:
/// they are still told as his.
#[test]
fn a_long_text_before_a_question_is_his_echo_to_its_first_words() {
    let mut rig = over_jarvis("demain il fera beau sur toute la région");
    let turn = TurnId::new("t1");
    for _ in 0..20 {
        let text = "Ensuite je range chaque document dans un dossier par année.";
        rig.hearing.said(&turn, text, Lang::Fr, rig.now);
    }
    let asks = "Je vais supprimer le fichier, je le fais ?";
    (rig.hearing).said(&TurnId::new("q1"), asks, Lang::Fr, rig.now);
    rig.hearing.turn_ended(&TurnId::new("q1"), rig.now);
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 2_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(events, []);
}

/// The turn ends without another word while its question sounds
/// (`tts.silent`): he speaks still.
#[test]
fn a_turn_over_during_its_question_leaves_him_speaking() {
    let mut rig = over_jarvis("oui");
    let (turn, asked) = (TurnId::new("t1"), TurnId::new("q1"));
    let asks = "Je vais supprimer le fichier, je le fais ?";
    rig.hearing.said(&asked, asks, Lang::Fr, rig.now);
    rig.hearing.turn_ended(&asked, rig.now);
    rig.hearing.silent(&turn, rig.now);
    rig.hearing.sounds(asked, rig.now);
    rig.hearing.turn_ended(&turn, rig.now);
    rig.hearing.silent(&turn, rig.now);
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 512, true).into_iter().flatten().collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(events, [], "« oui » alone over his voice may be his");
}

/// A rig whose recognizer hears `text` while Jarvis says `said`.
fn over_said(said: &str, text: &str) -> Rig {
    let mut rig = rig(text, Lang::Fr);
    let turn = TurnId::new("t1");
    rig.hearing.said(&turn, said, Lang::Fr, rig.now);
    rig.hearing.sounds(turn, rig.now);
    rig
}

/// A rig whose stream hears nothing and whose short take hears `heard`,
/// while Jarvis says `said` when `Some`.
fn short_over(said: Option<&str>, heard: &str) -> Rig {
    let mut rig = rig_of(
        ScriptedStt::new(
            Vec::new(),
            Duration::from_millis(200),
            Duration::from_secs(30),
        )
        .hearing_short(&[heard]),
    );
    if let Some(said) = said {
        let turn = TurnId::new("t1");
        rig.hearing.said(&turn, said, Lang::Fr, rig.now);
        rig.hearing.sounds(turn, rig.now);
    }
    rig
}

#[test]
fn attends_tais_toi_and_chut_said_alone_after_echo_cut_jarvis() {
    for word in ["attends", "tais-toi", "chut"] {
        let mut rig = over_jarvis(&format!("demain il fera beau sur toute la {word}"));
        let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
            .into_iter()
            .flatten()
            .collect();
        events.extend(rig.read(3_000, false, true));
        assert_eq!(
            texts(&events),
            ["BargeIn".to_owned(), format!("final: {word}")],
            "{word}"
        );
    }
}

#[test]
fn unsaid_stop_arriving_with_trailing_echo_in_one_chunk_cuts_jarvis() {
    // Chunk 1 sets echo_words on the first 4 words; chunk 2 delivers trailing
    // echo words and the stop together, as a 1.12 s streaming chunk does.
    for (tail, word) in [
        ("la attends", "attends"),
        ("sur toute la chut", "chut"),
        ("sur toute la tais-toi", "tais-toi"),
    ] {
        let mut rig = over_jarvis(&format!("demain il fera beau {tail}"));
        assert_eq!(rig.read(2_000, false, true), []);
        let mut events = rig.block(&[(800, true)], true);
        assert_eq!(events, [], "{tail}: first chunk is echo only");
        events.extend(rig.block(&[(1_024, true)], true));
        events.extend(rig.read(3_000, false, true));
        assert_eq!(
            texts(&events),
            ["BargeIn".to_owned(), format!("final: {word}")],
            "{tail}"
        );
    }
}

#[test]
fn attends_tais_toi_and_chut_recovered_as_short_takes_cut_jarvis_only_when_unsaid() {
    for (heard, expected, own_sentence) in [
        ("Attends, attends.", "attends", "Attends un peu."),
        ("Tais-toi, tais-toi.", "tais-toi", "Il lui a dit tais-toi."),
        ("Chut, chut.", "chut", "Il a dit chut."),
    ] {
        let mut rig = short_over(Some(SAID), heard);
        assert_eq!(
            texts(&rig.utterance(true)),
            ["BargeIn".to_owned(), format!("final: {expected}")],
            "{heard}"
        );

        let mut own = short_over(Some(own_sentence), heard);
        assert_eq!(own.utterance(true), [], "Jarvis said {own_sentence}");
    }
    // « tais-toi » is echo only when Jarvis said both words.
    let mut half = short_over(Some("C'est pour toi."), "Tais-toi !");
    let events = half.utterance(true);
    assert_eq!(texts(&events), ["BargeIn", "final: tais-toi"]);
}

#[test]
fn attends_tais_toi_and_chut_said_by_jarvis_do_not_cut_him_after_echo() {
    for (said, echo) in [
        (
            "Demain il fera beau, attends un peu.",
            "demain il fera beau attends",
        ),
        ("Il a dit chut dans la salle.", "il a dit chut"),
        ("Il lui a dit tais-toi ce matin.", "il lui a dit tais-toi"),
    ] {
        let mut rig = over_said(said, echo);
        let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
            .into_iter()
            .flatten()
            .collect();
        events.extend(rig.read(3_000, false, true));
        assert_eq!(events, [], "{said} / {echo}");
    }
    // Only « toi » in Jarvis's speech: « tais-toi » still cuts him.
    let mut rig = over_said(
        "Demain il fera beau pour toi.",
        "demain il fera beau tais-toi",
    );
    let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(rig.read(3_000, false, true));
    assert_eq!(texts(&events), ["BargeIn", "final: tais-toi"]);
}

#[test]
fn chut_of_jarvis_s_chute_never_cuts_him() {
    let mut after = over_said(
        "Demain la chute des températures commence.",
        "demain la chut",
    );
    let mut events: Vec<VoiceEvent> = replay(&mut after, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(after.read(3_000, false, true));
    assert_eq!(events, []);

    let mut first = over_said("Chute de neige demain matin.", "chut");
    let mut events: Vec<VoiceEvent> = replay(&mut first, 2_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(first.read(3_000, false, true));
    assert_eq!(events, []);

    // « chute » itself after unrelated echo does not cut either.
    let mut chute = over_jarvis("demain il fera beau sur toute la chute");
    let mut events: Vec<VoiceEvent> = replay(&mut chute, 3_000, true)
        .into_iter()
        .flatten()
        .collect();
    events.extend(chute.read(3_000, false, true));
    assert_eq!(events, []);
}

#[test]
fn arrete_and_silence_keep_their_behaviour_over_voice() {
    for word in ["arrête", "silence"] {
        let mut rig = over_jarvis(&format!("demain il fera beau sur toute la {word}"));
        let mut events: Vec<VoiceEvent> = replay(&mut rig, 3_000, true)
            .into_iter()
            .flatten()
            .collect();
        events.extend(rig.read(3_000, false, true));
        assert_eq!(events, [], "{word}");
    }
    let mut arrete = short_over(Some(SAID), "Arrête !");
    let events = arrete.utterance(true);
    assert_eq!(texts(&events), ["BargeIn", "final: arrête"]);
    let mut own_arrete = short_over(Some("Arrête de courir."), "Arrête !");
    assert_eq!(own_arrete.utterance(true), []);
    let mut silence = short_over(Some(SAID), "Silence !");
    assert_eq!(silence.utterance(true), []);
}

#[test]
fn attends_tais_toi_and_chut_are_not_recovered_while_jarvis_is_silent() {
    for heard in ["Attends !", "Tais-toi !", "Chut !"] {
        let mut rig = short_over(None, heard);
        assert_eq!(rig.utterance(true), [], "{heard}");
    }
    // « arrête » stays recovered while silent.
    let mut arrete = short_over(None, "Arrête !");
    let events = arrete.utterance(true);
    assert_eq!(texts(&events), ["final: arrête"]);
}
