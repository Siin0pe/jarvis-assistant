//! The name in a transcript: a spelling of it anywhere wakes Jarvis
//! (ADR-0245), written as a recognizer writes it.

use jarvis_voice::names_jarvis;

/// Checks every text, and lists every one that fails, not only the first.
fn check(texts: &[&str], named: bool) {
    let failures: Vec<&&str> = texts
        .iter()
        .filter(|text| names_jarvis(text) != named)
        .collect();
    assert!(failures.is_empty(), "expected {named}: {failures:?}");
}

#[test]
fn the_name_is_heard_wherever_it_stands() {
    check(
        &[
            "Jarvis.",
            "Jarvis quelle heure est-il ?",
            "Merci Jarvis.",
            "Demande à Jarvis.",
            "Jarvis a dit qu'il allait pleuvoir.",
            "I talked to Jarvis about it.",
            "Jarvis's voice is too loud.",
        ],
        true,
    );
    let long = "et puis ".repeat(100);
    check(
        &[&format!("{long}tu vois Jarvis ce que je veux dire")],
        true,
    );
}

#[test]
fn spellings_of_the_name_count() {
    check(
        &[
            "Jarvisse, quelle heure est-il ?",
            "Dis Jarvi, quelle heure est-il ?",
            "JARVIS, stop.",
            "Javis, quelle heure est-il ?",
            "J'arvis, quelle heure est-il ?",
            "J\u{2019}arvis, mets de la musique.",
            "J'avvis, quelle heure est-il ?",
            "Jardis, éteins la lumière.",
            "Jarvist, éteins la lumière.",
            "Jarves, what time is it?",
            "J'arvice, éteins la lumière.",
            "J'arviste, éteins la lumière.",
        ],
        true,
    );
}

#[test]
fn other_words_are_not_the_name() {
    check(
        &[
            "Hey Charvis, play some music.",
            "Travis, quelle heure est-il ?",
            "Tavis, éteins la lumière.",
            "Parvis, quelle heure est-il ?",
            "Chavez, éteins la lumière.",
            "Shavis",
            "Tchavis ?",
            "Heyjarvis, what time is it?",
            "Okjarvis, la météo.",
            "Davis, quelle heure est-il ?",
            "Drarvis.",
            "Garvis.",
            "Zarvis !",
            "J'arrive !",
            "We sailed to Jervis Bay.",
            "Gervais, tu viens ?",
            "Il fait beau.",
            "",
        ],
        false,
    );
}
