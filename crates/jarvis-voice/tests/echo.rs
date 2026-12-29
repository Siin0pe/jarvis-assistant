//! The echo filter on a corpus of phrases: Jarvis's echo ignored,
//! a real interruption kept, « stop » always kept.
//!
//! Each echo below is what a recognizer may write of Jarvis's sentence once
//! echo cancellation left part of it: words dropped, an ending misheard, a
//! word replaced. Each interruption is what a user says over that sentence,
//! sharing its common words. The share of [`EchoSettings::default`] was chosen
//! between the two, with room on both sides.

use std::time::{Duration, Instant};

use jarvis_protocol::Lang::{self, En, Fr};
use jarvis_protocol::TurnId;
use jarvis_voice::{EchoFilter, EchoSettings, Heard, SHORT_PHRASE_WORDS};

/// Jarvis's sentence, then transcripts of its echo.
const ECHOES: &[(Lang, &str, &[&str])] = &[
    (
        Fr,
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
        Fr,
        "Ta réunion avec Claire est déplacée à demain, quatorze heures.",
        &[
            "ta réunion avec claire est déplacée à demain",
            "la réunion avec claire est déplacé à demain quatorze heures",
            "réunion avec claire est déplacée",
            "avec Claire, est déplacée à demain.",
        ],
    ),
    (
        Fr,
        "J'ai trouvé trois fichiers dans le dossier Documents.",
        &[
            "j'ai trouvé trois fichiers dans le dossier documents",
            "trouvé trois fichier dans le dossier",
            "j ai trouvé trois fichiers dans le dossier document",
        ],
    ),
    (
        En,
        "It is ten past twelve and the weather is sunny in London.",
        &[
            "it is ten past twelve and the weather is sunny",
            "ten past twelve and the weather",
            "the whether is sunny in london",
        ],
    ),
    (
        Fr,
        "Il est 10 h 12 et il fait 18 degrés.",
        &[
            "il est dix heures douze et il fait dix huit degrés",
            "dix heures douze et il fait dix-huit degrés",
        ],
    ),
    (
        Fr,
        "Je peux envoyer ce message à Paul. Je continue ?",
        &[
            "je peux envoyer ce message à paul",
            "envoyer ce message à paul je continue",
            "je continue",
        ],
    ),
    // A confirmation card's question (ADR-0157).
    (
        Fr,
        "Je vais supprimer notes.txt, je le fais ?",
        &["je vais supprimer notes txt", "je le fais", "le fais"],
    ),
];

/// Jarvis's sentence, then what a user says over it.
const INTERRUPTIONS: &[(Lang, &str, &[&str])] = &[
    // What accepts a card is never taken for its question.
    (
        Fr,
        "Je vais supprimer notes.txt, je le fais ?",
        &["d'accord", "ok d'accord", "supprime le", "vas y"],
    ),
    (
        Fr,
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
        Fr,
        "Ta réunion avec Claire est déplacée à demain, quatorze heures.",
        &[
            "annule la réunion avec paul",
            "et celle de jeudi",
            "non pas avec claire",
        ],
    ),
    (
        Fr,
        "J'ai trouvé trois fichiers dans le dossier Documents.",
        &[
            "ouvre le premier fichier",
            "cherche plutôt dans le dossier images",
            "lis les",
        ],
    ),
    (
        En,
        "It is ten past twelve and the weather is sunny in London.",
        &[
            "what about tomorrow in paris",
            "is it going to rain",
            "thanks",
        ],
    ),
];

fn turn(id: &str) -> TurnId {
    TurnId::new(id)
}

/// A filter that is hearing Jarvis say `sentence`, in `lang`, at `now`.
fn speaking(settings: EchoSettings, lang: Lang, sentence: &str, now: Instant) -> EchoFilter {
    let mut filter = EchoFilter::new(settings);
    filter.said(&turn("a"), sentence, lang, now);
    filter
}

/// Whether `settings` judge every transcript of `corpus` as `expected`
/// while Jarvis speaks its sentence, and the first one they do not.
fn misjudged<'a>(
    settings: EchoSettings,
    corpus: &[(Lang, &str, &[&'a str])],
    expected: Heard,
) -> Option<&'a str> {
    let now = Instant::now();
    corpus.iter().find_map(|(lang, sentence, heard)| {
        let filter = speaking(settings, *lang, sentence, now);
        heard
            .iter()
            .copied()
            .find(|text| filter.judge(text, *lang, now) != expected)
    })
}

/// Whether `settings` classify the whole corpus right.
fn corpus_right(settings: EchoSettings) -> bool {
    misjudged(settings, ECHOES, Heard::Echo).is_none()
        && misjudged(settings, INTERRUPTIONS, Heard::User).is_none()
}

#[test]
fn the_echo_of_what_jarvis_says_is_ignored() {
    assert_eq!(
        misjudged(EchoSettings::default(), ECHOES, Heard::Echo),
        None
    );
}

#[test]
fn a_real_interruption_is_kept() {
    assert_eq!(
        misjudged(EchoSettings::default(), INTERRUPTIONS, Heard::User),
        None
    );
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
    // 0.7, a step inside each end.
    let proposed = (EchoSettings::default().echo_share * 20.0).round();
    assert!((proposed - 14.0).abs() < f32::EPSILON, "{proposed}/20");
}

#[test]
fn stop_alone_is_always_kept() {
    let now = Instant::now();
    // Jarvis says « stop » himself: a « stop » heard is still the user's.
    let mut filter = speaking(
        EchoSettings::default(),
        Fr,
        "Dis stop pour m'arrêter. Stop.",
        now,
    );
    for text in ["stop", "Stop !", "STOP.", " stop "] {
        assert_eq!(filter.judge(text, Fr, now), Heard::User, "{text:?}");
    }
    filter.stopped(&turn("a"), now);
    assert_eq!(filter.judge("stop", Fr, now), Heard::User);
    // In a longer phrase of his, « stop » is his echo.
    assert_eq!(
        filter.judge("dis stop pour m'arrêter", Fr, now),
        Heard::Echo
    );
}

#[test]
fn yes_or_no_alone_counts_only_once_jarvis_has_finished() {
    let now = Instant::now();
    let mut asked = speaking(
        EchoSettings::default(),
        Fr,
        "Je supprime le fichier ? Dis oui ou non.",
        now,
    );
    for text in ["oui", "Non.", "yes", "no"] {
        assert_eq!(asked.judge(text, Fr, now), Heard::Echo, "{text:?}");
    }
    asked.stopped(&turn("a"), now);
    let after = now + Duration::from_millis(500);
    for text in ["oui", "Non.", "yes", "no"] {
        assert_eq!(asked.judge(text, Fr, after), Heard::User, "{text:?}");
    }
    // Nothing said yet: the user's.
    let quiet = EchoFilter::new(EchoSettings::default());
    assert_eq!(quiet.judge("oui", Fr, now), Heard::User);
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
        Fr,
        "Il est dix heures douze.",
        now,
    );
    assert_eq!(filter.judge("il est", Fr, now), Heard::Echo);
    assert_eq!(filter.judge("dix", Fr, now), Heard::Echo);
    assert_eq!(filter.judge("il pleut", Fr, now), Heard::User);
    assert_eq!(filter.judge("attends", Fr, now), Heard::User);
}

#[test]
fn the_echo_is_ignored_until_the_tail_ends() {
    let settings = EchoSettings::default();
    let now = Instant::now();
    let sentence = "Il est dix heures douze et il fait beau à Paris.";
    let echo = "il fait beau à paris";
    let mut filter = speaking(settings, Fr, sentence, now);
    let stop = now + Duration::from_secs(3);
    filter.stopped(&turn("a"), stop);
    let just_before = stop + settings.tail.saturating_sub(Duration::from_millis(1));
    assert_eq!(filter.judge(echo, Fr, just_before), Heard::Echo);
    assert_eq!(filter.judge(echo, Fr, stop + settings.tail), Heard::User);
}

#[test]
fn a_turn_without_its_end_keeps_jarvis_speaking() {
    let settings = EchoSettings::default();
    let now = Instant::now();
    let filter = speaking(settings, Fr, "Il fait beau à Paris.", now);
    // No `stopped`: the echo stays possible, as the caller must report the
    // end of a turn whose voice never sounded.
    let later = now + settings.tail * 10;
    assert_eq!(filter.judge("il fait beau à paris", Fr, later), Heard::Echo);
}

#[test]
fn the_previous_answer_is_kept_while_its_echo_can_arrive() {
    let settings = EchoSettings::default();
    let now = Instant::now();
    let mut filter = speaking(
        settings,
        Fr,
        "La réunion valide le budget pour Annecy.",
        now,
    );
    filter.stopped(&turn("a"), now);
    // A notice starts right after; the answer's echo arrives during it.
    let notice = now + Duration::from_secs(1);
    filter.said(&turn("b"), "Le compte rendu est prêt.", Fr, notice);
    assert_eq!(
        filter.judge("la réunion valide le budget", Fr, notice),
        Heard::Echo
    );
    filter.stopped(&turn("b"), notice);
    // A new answer once every echo is over forgets the old ones.
    let later = notice + settings.tail;
    filter.said(&turn("c"), "Bonjour.", Fr, later);
    assert_eq!(
        filter.judge("la réunion valide le budget", Fr, later),
        Heard::User
    );
}

#[test]
fn an_earlier_turns_end_leaves_the_next_one_speaking() {
    let settings = EchoSettings::default();
    let now = Instant::now();
    let mut filter = speaking(settings, Fr, "La réunion valide le budget.", now);
    // The notice is queued while the answer still plays, then the answer's
    // last sound ends it.
    filter.said(&turn("b"), "Le compte rendu est prêt pour Annecy.", Fr, now);
    filter.stopped(&turn("a"), now);
    let later = now + settings.tail * 2;
    assert_eq!(
        filter.judge("le compte rendu est prêt", Fr, later),
        Heard::Echo
    );
    // « oui » alone is still echo: the notice is playing.
    assert_eq!(filter.judge("oui", Fr, later), Heard::Echo);
}

#[test]
fn a_long_turn_keeps_all_its_words() {
    let now = Instant::now();
    let settings = EchoSettings {
        kept_chars: 10,
        ..EchoSettings::default()
    };
    // The first sentence may still be playing when the last one is given.
    let mut filter = speaking(settings, Fr, "La réunion valide le budget.", now);
    for _ in 0..20 {
        filter.said(&turn("a"), "Une autre phrase bien plus longue.", Fr, now);
    }
    assert_eq!(
        filter.judge("la réunion valide le budget", Fr, now),
        Heard::Echo
    );
}

#[test]
fn only_the_latest_characters_of_earlier_turns_are_kept() {
    let now = Instant::now();
    let mut filter = speaking(
        EchoSettings {
            kept_chars: 10,
            ..EchoSettings::default()
        },
        En,
        "alpha bravo charlie",
        now,
    );
    filter.said(&turn("b"), "delta echo foxtrot", En, now);
    // 17 characters of turn « a », 10 kept at most: « alpha » and « bravo »
    // went, « charlie » (7) is left.
    assert_eq!(filter.judge("alpha bravo", En, now), Heard::User);
    assert_eq!(filter.judge("charlie delta", En, now), Heard::Echo);
}

#[test]
fn a_transcript_without_words_is_nothing() {
    let now = Instant::now();
    let filter = speaking(EchoSettings::default(), Fr, "Bonjour.", now);
    assert_eq!(filter.judge(" … ", Fr, now), Heard::Nothing);
    assert_eq!(filter.judge("", Fr, now), Heard::Nothing);
}

#[test]
fn the_default_settings_are_the_proposed_ones() {
    let settings = EchoSettings::default();
    assert!((settings.echo_share - 0.7).abs() < f32::EPSILON);
    assert_eq!(settings.tail, Duration::from_secs(6));
    assert_eq!(settings.kept_chars, 600);
}

#[test]
fn a_share_of_one_is_allowed_and_needs_every_word() {
    let now = Instant::now();
    let filter = speaking(
        EchoSettings {
            echo_share: 1.0,
            ..EchoSettings::default()
        },
        En,
        "alpha bravo charlie",
        now,
    );
    assert_eq!(filter.judge("alpha bravo charlie", En, now), Heard::Echo);
    assert_eq!(filter.judge("alpha bravo delta", En, now), Heard::User);
}

#[test]
fn an_earlier_turn_that_fills_the_kept_characters_exactly_is_kept() {
    let now = Instant::now();
    // « alpha » and « bravo » are 10 characters together.
    let mut filter = speaking(
        EchoSettings {
            kept_chars: 10,
            ..EchoSettings::default()
        },
        En,
        "alpha bravo",
        now,
    );
    filter.said(&turn("b"), "delta echo", En, now);
    assert_eq!(filter.judge("alpha bravo", En, now), Heard::Echo);
}

#[test]
fn unsaid_stops_are_echo_when_jarvis_said_or_started_them() {
    let now = Instant::now();
    let chute = speaking(
        EchoSettings::default(),
        Fr,
        "La chute des températures commence demain.",
        now,
    );
    assert_eq!(chute.judge("chut", Fr, now), Heard::Echo);

    let toi_only = speaking(EchoSettings::default(), Fr, "C'est pour toi.", now);
    assert_eq!(toi_only.judge("tais-toi", Fr, now), Heard::User);

    let both = speaking(
        EchoSettings::default(),
        Fr,
        "Il lui a dit tais-toi ce matin.",
        now,
    );
    assert_eq!(both.judge("tais-toi", Fr, now), Heard::Echo);
}
