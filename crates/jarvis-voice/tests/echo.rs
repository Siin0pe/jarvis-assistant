//! The echo filter on a corpus of phrases (JAR-104): Jarvis's echo ignored,
//! a real interruption kept, « stop » always kept.
//!
//! Each echo below is what a recognizer may write of Jarvis's sentence once
//! echo cancellation left part of it: words dropped, an ending misheard, a
//! word replaced. Each interruption is what a user says over that sentence,
//! sharing its common words. The share of [`EchoSettings::default`] was chosen
//! between the two, with room on both sides.

use std::time::{Duration, Instant};

use jarvis_voice::{EchoError, EchoFilter, EchoSettings, Heard, SHORT_PHRASE_WORDS};

/// Jarvis's sentence, then transcripts of its echo.
const ECHOES: &[(&str, &[&str])] = &[
    (
        "Il est dix heures douze et il fait beau à Paris.",
        &[
            "il est dix heures douze et il fait beau à paris",
            "est dix heure douze il fait beau",
            "il et dix heures douze et il fait beau",
            "il fait beau à paris",
            "dix heures douze et il fait",
        ],
    ),
    (
        "Ta réunion avec Claire est déplacée à demain, quatorze heures.",
        &[
            "ta réunion avec claire est déplacée à demain",
            "la réunion avec claire est déplacé à demain quatorze heures",
            "réunion avec claire est déplacée",
            "avec Claire, est déplacée à demain.",
        ],
    ),
    (
        "J'ai trouvé trois fichiers dans le dossier Documents.",
        &[
            "j'ai trouvé trois fichiers dans le dossier documents",
            "trouvé trois fichier dans le dossier",
            "j ai trouvé trois fichiers dans le dossier document",
        ],
    ),
    (
        "It is ten past twelve and the weather is sunny in London.",
        &[
            "it is ten past twelve and the weather is sunny",
            "ten past twelve and the weather",
            "the whether is sunny in london",
        ],
    ),
    (
        "Je peux envoyer ce message à Paul. Je continue ?",
        &[
            "je peux envoyer ce message à paul",
            "envoyer ce message à paul je continue",
            "je continue",
        ],
    ),
];

/// Jarvis's sentence, then what a user says over it.
const INTERRUPTIONS: &[(&str, &[&str])] = &[
    (
        "Il est dix heures douze et il fait beau à Paris.",
        &[
            "non attends je voulais lyon",
            "quelle heure est il à tokyo",
            "et demain il fera beau",
            "attends",
            "merci jarvis",
            "c'est bon je sais",
        ],
    ),
    (
        "Ta réunion avec Claire est déplacée à demain, quatorze heures.",
        &[
            "annule la réunion avec paul",
            "et celle de jeudi",
            "non pas avec claire",
        ],
    ),
    (
        "J'ai trouvé trois fichiers dans le dossier Documents.",
        &[
            "ouvre le premier fichier",
            "cherche plutôt dans le dossier images",
            "lis les",
        ],
    ),
    (
        "It is ten past twelve and the weather is sunny in London.",
        &[
            "what about tomorrow in paris",
            "is it going to rain",
            "thanks",
        ],
    ),
];

fn filter(settings: EchoSettings) -> EchoFilter {
    match EchoFilter::new(settings) {
        Ok(filter) => filter,
        Err(error) => panic!("settings refused: {error}"),
    }
}

/// A filter that is hearing Jarvis say `sentence` at `now`.
fn speaking(settings: EchoSettings, sentence: &str, now: Instant) -> EchoFilter {
    let mut filter = filter(settings);
    filter.said(sentence, now);
    filter
}

/// Whether `settings` classify the whole corpus right while Jarvis speaks.
fn corpus_right(settings: EchoSettings) -> bool {
    let now = Instant::now();
    let echoes = ECHOES.iter().all(|(sentence, heard)| {
        let filter = speaking(settings, sentence, now);
        heard
            .iter()
            .all(|text| filter.judge(text, now) == Heard::Echo)
    });
    let users = INTERRUPTIONS.iter().all(|(sentence, heard)| {
        let filter = speaking(settings, sentence, now);
        heard
            .iter()
            .all(|text| filter.judge(text, now) == Heard::User)
    });
    echoes && users
}

#[test]
fn the_echo_of_what_jarvis_says_is_ignored() {
    let now = Instant::now();
    for (sentence, heard) in ECHOES {
        let filter = speaking(EchoSettings::default(), sentence, now);
        for text in *heard {
            assert_eq!(filter.judge(text, now), Heard::Echo, "{text:?}");
        }
    }
}

#[test]
fn a_real_interruption_is_kept() {
    let now = Instant::now();
    for (sentence, heard) in INTERRUPTIONS {
        let filter = speaking(EchoSettings::default(), sentence, now);
        for text in *heard {
            assert_eq!(filter.judge(text, now), Heard::User, "{text:?}");
        }
    }
}

/// The proposed share sits inside the range of shares that classify the
/// whole corpus, a step of 0.05 away from each end. The corpus is right
/// from 0.65 to 0.8: its interruptions share 0.6 of their words with
/// Jarvis's sentence at most (« et demain il fera beau »), its echoes 0.8 at
/// least (« la réunion avec claire est déplacé à demain quatorze heures »).
#[test]
fn the_proposed_share_is_inside_the_corpus_range() {
    let right: Vec<u8> = (1..=20u8)
        .filter(|twentieths| {
            corpus_right(EchoSettings {
                echo_share: f32::from(*twentieths) / 20.0,
                ..EchoSettings::default()
            })
        })
        .collect();
    let (Some(&lowest), Some(&highest)) = (right.first(), right.last()) else {
        panic!("no share classifies the corpus");
    };
    assert!(
        right.windows(2).all(|pair| pair[1] == pair[0] + 1),
        "{right:?}"
    );
    assert_eq!((lowest, highest), (13, 16), "corpus range moved");
    let proposed = (EchoSettings::default().echo_share * 20.0).round();
    assert!(
        f32::from(lowest) < proposed && proposed < f32::from(highest),
        "corpus right from {lowest}/20 to {highest}/20, proposed {proposed}/20"
    );
}

#[test]
fn stop_alone_is_always_kept() {
    let now = Instant::now();
    // Jarvis says « stop » himself: a « stop » heard is still the user's.
    let mut filter = speaking(
        EchoSettings::default(),
        "Dis stop pour m'arrêter. Stop.",
        now,
    );
    for text in ["stop", "Stop !", "STOP.", " stop "] {
        assert_eq!(filter.judge(text, now), Heard::User, "{text:?}");
    }
    filter.stopped(now);
    assert_eq!(filter.judge("stop", now), Heard::User);
    // In a longer phrase of his, « stop » is his echo.
    assert_eq!(filter.judge("dis stop pour m'arrêter", now), Heard::Echo);
}

#[test]
fn yes_or_no_alone_counts_only_once_jarvis_has_finished() {
    let now = Instant::now();
    let mut asked = speaking(
        EchoSettings::default(),
        "Je supprime le fichier ? Dis oui ou non.",
        now,
    );
    for text in ["oui", "Non.", "yes", "no"] {
        assert_eq!(asked.judge(text, now), Heard::Echo, "{text:?}");
    }
    asked.stopped(now);
    let after = now + Duration::from_millis(500);
    for text in ["oui", "Non.", "yes", "no"] {
        assert_eq!(asked.judge(text, after), Heard::User, "{text:?}");
    }
    // Nothing said yet: the user's.
    let quiet = filter(EchoSettings::default());
    assert_eq!(quiet.judge("oui", now), Heard::User);
}

#[test]
fn a_short_phrase_cuts_only_with_a_word_jarvis_did_not_say() {
    assert_eq!(SHORT_PHRASE_WORDS, 2);
    let now = Instant::now();
    // A share of 0.5 would take one known word of two for echo.
    let filter = speaking(
        EchoSettings {
            echo_share: 0.5,
            ..EchoSettings::default()
        },
        "Il est dix heures douze.",
        now,
    );
    assert_eq!(filter.judge("il est", now), Heard::Echo);
    assert_eq!(filter.judge("dix", now), Heard::Echo);
    assert_eq!(filter.judge("il pleut", now), Heard::User);
    assert_eq!(filter.judge("attends", now), Heard::User);
}

#[test]
fn the_echo_is_ignored_until_the_tail_ends() {
    let settings = EchoSettings::default();
    let now = Instant::now();
    let sentence = "Il est dix heures douze et il fait beau à Paris.";
    let echo = "il fait beau à paris";
    let mut filter = speaking(settings, sentence, now);
    let stop = now + Duration::from_secs(3);
    filter.stopped(stop);
    let just_before = stop + settings.tail - Duration::from_millis(1);
    assert_eq!(filter.judge(echo, just_before), Heard::Echo);
    assert_eq!(filter.judge(echo, stop + settings.tail), Heard::User);
}

#[test]
fn the_previous_answer_is_kept_while_its_echo_can_arrive() {
    let settings = EchoSettings::default();
    let now = Instant::now();
    let mut filter = speaking(settings, "La réunion valide le budget pour Annecy.", now);
    filter.stopped(now);
    // A notice starts right after; the answer's echo arrives during it.
    let notice = now + Duration::from_secs(1);
    filter.said("Le compte rendu est prêt.", notice);
    assert_eq!(
        filter.judge("la réunion valide le budget", notice),
        Heard::Echo
    );
    filter.stopped(notice);
    // A new answer once every echo is over forgets the old one.
    let later = notice + settings.tail;
    filter.said("Bonjour.", later);
    assert_eq!(
        filter.judge("la réunion valide le budget", later),
        Heard::User
    );
}

#[test]
fn only_the_latest_characters_are_kept() {
    let now = Instant::now();
    let mut filter = speaking(
        EchoSettings {
            kept_chars: 20,
            ..EchoSettings::default()
        },
        "alpha bravo charlie",
        now,
    );
    filter.said("delta echo foxtrot", now);
    // 33 characters of words said, 20 kept at most: the oldest words go
    // until « delta echo foxtrot » (16) is left.
    assert_eq!(filter.judge("delta echo foxtrot", now), Heard::Echo);
    assert_eq!(filter.judge("alpha bravo charlie", now), Heard::User);
}

#[test]
fn a_transcript_without_words_is_nothing() {
    let now = Instant::now();
    let filter = speaking(EchoSettings::default(), "Bonjour.", now);
    assert_eq!(filter.judge(" … ", now), Heard::Nothing);
    assert_eq!(filter.judge("", now), Heard::Nothing);
}

#[test]
fn a_share_out_of_range_is_refused() {
    for echo_share in [0.0, -0.5, 1.01, f32::NAN] {
        let settings = EchoSettings {
            echo_share,
            ..EchoSettings::default()
        };
        assert_eq!(
            EchoFilter::new(settings).err(),
            Some(EchoError::ShareOutOfRange)
        );
    }
}
