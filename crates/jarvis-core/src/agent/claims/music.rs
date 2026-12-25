//! « Je remets la chanson précédente »: an answer that says it drives the
//! music, in the present, the past or by the music itself, with no call
//! (JAR-553). Its verbs and its nouns say many other things (« je passe à la
//! suite », « la musique reprend un thème du jazz »), so the words are read in
//! order: the verb, what is played right after it, and what follows.
//! The tools bench reads these lists (`scripts/s1-bench/music-claims.mjs`).

use super::announcements::WAITS_FOR_THE_USER;
use super::words::{after_lead, starts_a_word, subordinate};

/// How an answer says it plays, pauses or skips, French then English,
/// besides the general claims (« je mets », « je lance », « j'ai mis »).
const VERBS: &[&str] = &[
    "je passe à un autre ",
    "je change pour un autre ",
    "je redémarre ",
    "je rejoue ",
    "on passe ",
    "je passe à une autre ",
    "je change pour une autre ",
    "je remets ",
    "je te remets ",
    "je relance ",
    "je te relance ",
    "je reprends ",
    "je passe ",
    "je te passe ",
    "je change ",
    "je te change ",
    "je reviens ",
    "je saute ",
    "je stoppe ",
    "je te mets ",
    "je te lance ",
    "j'arrête ",
    "j'ai remis ",
    "je t'ai remis ",
    "j'ai relancé ",
    "je t'ai relancé ",
    "j'ai repris ",
    "j'ai passé ",
    "j'ai sauté ",
    "j'ai stoppé ",
    "je suis passé ",
    "je suis passée ",
    "je suis revenu ",
    "je suis revenue ",
    "i skipped ",
    "i've skipped ",
    "i resumed ",
    "i've resumed ",
    "i started ",
    "i've started ",
    "i went back ",
];

/// The same in English as the answer often opens, with or without « I'm ».
const GERUNDS: &[&str] = &[
    "skipped ",
    "skipping ",
    "playing ",
    "resuming ",
    "pausing ",
    "stopping ",
    "changing ",
    "switching ",
    "going back ",
];

/// What may precede a gerund: « I'm now skipping ».
const BE: &[&str] = &["i'm ", "i am ", "i'm now ", "i am now ", "now ", ""];

/// Words between the verb and what is played.
const LINKS: &[&str] = &[
    "autre",
    "prochain",
    "prochaine",
    "à",
    "au",
    "aux",
    "ce",
    "cette",
    "d",
    "de",
    "directement",
    "donc",
    "immédiatement",
    "l",
    "la",
    "le",
    "maintenant",
    "suite",
    "sur",
    "ta",
    "ton",
    "tout",
    "back",
    "next",
    "now",
    "previous",
    "the",
    "this",
    "to",
    "your",
];

/// What is played, that has no other meaning here.
const PLAYED: &[&str] = &[
    "musique", "chanson", "morceau", "playlist", "song", "music", "track", "playback",
];

/// What is played too, but also a book's title or a story's reading.
const PLAYED_OR_NOT: &[&str] = &["titre", "piste", "lecture", "spotify", "celle", "celui"];

/// The song beside this one, with no noun: « je passe à la suivante ».
const NEIGHBOURS: &[&str] = &["suivant", "suivante", "précédent", "précédente"];

/// What may follow what is played, `PLAYED_OR_NOT` included.
const AFTER: &[&str] = &[
    "d'après",
    "en cours",
    "en lecture",
    "à nouveau",
    "de nouveau",
    "là où",
    "suivant",
    "suivante",
    "précédent",
    "précédente",
    "d'avant",
    "en pause",
    "sur spotify",
    "maintenant",
    "tout de suite",
    "again",
    "now",
    "on spotify",
];

/// What may follow `PLAYED` alone: « la chanson de Brel ».
const AFTER_PLAYED: &[&str] = &[
    "d", "de", "du", "des", "que", "qui", "sur", "pour", "on", "from",
];

/// What a `morceau de` something else is of: « le morceau de code ».
const NO_SONG: &[&str] = &[
    "code", "texte", "phrase", "papier", "pain", "viande", "bois",
];

/// Verbs that also go on to a subject: « je passe à la musique : le
/// baroque… ». What is played must be told apart, by `AFTER` or `APART`.
const TO_A_TOPIC: &[&str] = &[
    "je passe ",
    "je reviens ",
    "je suis passé ",
    "je suis passée ",
    "je suis revenu ",
    "je suis revenue ",
    "on passe ",
];

/// The words of `LINKS` that say which song.
const APART: &[&str] = &["autre", "ce", "cette", "prochain", "prochaine"];

/// The words of `LINKS` said of anything next, a book as well as a song.
const OTHERS: &[&str] = &["autre", "prochain", "prochaine"];

/// Verbs that also give back what was asked for: « je te remets la chanson :
/// Au clair de la lune… ».
const HANDS_OVER: &[&str] = &["je te remets ", "je te passe "];

/// Verbs that rewrite as well: « je change le titre » is of an article.
const REWRITES: &[&str] = &["je change ", "je reprends ", "j'ai repris "];

/// The words of `LINKS` that make a gerund's object the user's own song:
/// « playing music, reading and cooking » has none.
const DEFINITE: &[&str] = &["the", "this", "your", "next", "previous"];

/// Whole claims whose object is a pronoun: « je la remets ». « Je te le
/// remets : 4521 » is none, as `AFTER` or the end must follow.
const WITH_PRONOUN: &[&str] = &[
    "je la remets",
    "je le remets",
    "je te la remets",
    "je te le remets",
    "je la relance",
    "je le relance",
    "je te la relance",
    "je la mets en pause",
    "je le mets en pause",
    "je te la mets en pause",
    "je te le mets en pause",
];

/// The music as the subject, at the start of a sentence.
const SUBJECTS: &[&str] = &[
    "votre musique ",
    "musique ",
    "la musique ",
    "ta musique ",
    "la chanson ",
    "la lecture ",
    "le morceau ",
    "spotify ",
    "the music ",
    "your music ",
    "the song ",
    "music ",
    "playback ",
];

/// Words between that subject and what it now does.
const AUXILIARIES: &[&str] = &[
    "s",
    "de",
    "nouveau",
    "a",
    "bien",
    "désormais",
    "est",
    "maintenant",
    "mise",
    "mis",
    "été",
    "been",
    "has",
    "is",
    "now",
];

/// What the music is said to do. No tool was read: it is not known.
const STATES: &[&str] = &[
    "lancée",
    "en lecture",
    "joue",
    "en pause",
    "arrêté",
    "arrêtée",
    "coupée",
    "relancé",
    "relancée",
    "remise",
    "reprend",
    "repris",
    "repart",
    "redémarre",
    "paused",
    "stopped",
    "resumed",
    "playing again",
];

/// Words that open a sentence before the music, besides `SENTENCE_LEADS`.
const LEADS: &[&str] = &[
    "bien sûr",
    "c'est parti",
    "et voilà",
    "ça marche",
    "pas de souci",
    "sure",
    "of course",
    "ok",
    "okay",
];

/// Words right before a verb that make it tell when or how, not what is done.
const TIMES: &[&str] = &["quand", "lorsque", "comment", "when", "while", "how"];

/// What an offer is asked with, besides `WAITS_FOR_THE_USER`, which also
/// follows a claim: « je passe à la suivante, dis-moi si elle te plaît ».
const ASKS_BACK: &[&str] = &["dis-moi", "dis moi", "tell me", "let me know"];

/// Whether `sentence`, normalized, says the music is driven.
pub(super) fn claimed(sentence: &str) -> bool {
    let verb = VERBS
        .iter()
        .any(|verb| said(sentence, verb, |after| drives(verb, after)));
    let pronoun = WITH_PRONOUN
        .iter()
        .any(|claim| said(sentence, claim, |after| follows(after, false)));
    verb || pronoun || gerund(sentence) || state(sentence)
}

/// Whether `sentence`, normalized, may say so: « je passe à la suivante » is
/// also said of a quiz's question. Asked again, and kept when repeated.
pub(super) fn perhaps(sentence: &str) -> bool {
    VERBS.iter().any(|verb| {
        said(sentence, verb, |after| {
            let after = skip(after, LINKS);
            let word = first_word(after);
            NEIGHBOURS.contains(&word) && follows(&after[word.len()..], false)
        })
    })
}

/// Whether `verb`, followed by `after`, drives the music.
fn drives(verb: &str, after: &str) -> bool {
    let Some(played) = played(after) else {
        return false;
    };
    // « Je reviens sur cette chanson : elle date de 1959. »
    let a_topic =
        TO_A_TOPIC.contains(&verb) && (played.linked_by(&["sur"]) || !played.linked_by(APART));
    // « Je change de titre » is of a song.
    let a_title = REWRITES.contains(&verb) && played.word == "titre" && !played.linked_by(&["de"]);
    // « Je passe à une autre lecture, plus facile. »
    let another = !played.sure && (verb.contains(" autre ") || played.linked_by(OTHERS));
    let handed_over = HANDS_OVER.contains(&verb) && played.rest.trim_start().starts_with(':');
    let music = played.rest_starts_with_after() || !(a_topic || a_title || another || handed_over);
    music && follows(played.rest, played.sure) && !played.is_no_song()
}

/// Whether `text`, normalized, the start of an answer, may still say so. Read
/// word by word: « La musique classique… » goes out at its third word
/// (ENF-01).
pub(super) fn could_begin(text: &str) -> bool {
    let text = opening(text);
    let begins = |start: &str, goes_on: fn(&str) -> bool| {
        start.starts_with(text) || text.strip_prefix(start).is_some_and(goes_on)
    };
    let to_what_is_played = |after: &str| {
        let after = skip(after, LINKS);
        is_open(after) || played(after).is_some() || NEIGHBOURS.contains(&first_word(after))
    };
    let to_a_state = |after: &str| {
        let after = skip(after, AUXILIARIES);
        is_open(after)
            || STATES.iter().any(|state| {
                state.starts_with(after) || after.strip_prefix(state).is_some_and(may_follow)
            })
    };
    LEADS.iter().any(|lead| lead.starts_with(text))
        || VERBS.iter().any(|verb| begins(verb, to_what_is_played))
        || WITH_PRONOUN.iter().any(|claim| begins(claim, |_| true))
        || SUBJECTS.iter().any(|subject| begins(subject, to_a_state))
        || BE.iter().any(|be| {
            be.starts_with(text)
                || text.strip_prefix(be).is_some_and(|rest| {
                    GERUNDS.iter().any(|gerund| {
                        gerund.starts_with(rest)
                            || rest.strip_prefix(gerund).is_some_and(to_what_is_played)
                    })
                })
        })
}

/// Whether Jarvis says `claim` of its own in `sentence`, neither quoted, nor
/// under a condition, nor offered, `goes_on` judging the words after it.
fn said(sentence: &str, claim: &str, goes_on: impl Fn(&str) -> bool) -> bool {
    sentence.match_indices(claim).any(|(at, _)| {
        let (before, after) = (&sentence[..at], &sentence[at + claim.len()..]);
        starts_a_word(sentence, at)
            && !subordinate(before)
            && !TIMES.contains(&last_word(before))
            && !before.contains(['«', '"', '“'])
            && !offered(before, after)
            && goes_on(after)
    })
}

/// Whether the user is asked first: « si tu veux, je relance la musique »,
/// « je relance la musique quand tu veux ». What follows « dis-moi » asks for
/// something else.
fn offered(before: &str, after: &str) -> bool {
    let until_asked = ASKS_BACK
        .iter()
        .filter_map(|words| after.find(words))
        .min()
        .map_or(after, |at| &after[..at]);
    [before, until_asked]
        .iter()
        .any(|words| WAITS_FOR_THE_USER.iter().any(|wait| words.contains(wait)))
}

/// « Skipping to the next song. », « I'm now resuming your music. »: at the
/// start only, and the end must follow, as « changing the music is easy » is
/// no claim.
fn gerund(sentence: &str) -> bool {
    let sentence = opening(sentence);
    BE.iter()
        .filter_map(|be| sentence.strip_prefix(be))
        .any(|rest| {
            GERUNDS
                .iter()
                .filter_map(|gerund| rest.strip_prefix(gerund))
                .filter_map(played)
                .any(|played| {
                    let rest = played.rest.trim_start();
                    // « Playing music on Spotify requires an account. »
                    let rest = AFTER
                        .iter()
                        .find_map(|after| words_after(rest, after))
                        .unwrap_or(rest);
                    let ends = follows(rest, false);
                    ends && (!rest.starts_with(',') || played.linked_by(DEFINITE))
                })
        })
}

/// Whether `sentence` opens with the music and says what it now does.
fn state(sentence: &str) -> bool {
    let sentence = opening(sentence);
    SUBJECTS
        .iter()
        .filter_map(|subject| sentence.strip_prefix(subject))
        .any(|rest| {
            let does = skip(rest, AUXILIARIES);
            // « La musique reprend, plus lente », « The music stopped, and
            // everyone turned » tell a story.
            let told = |after: &str| does.len() == rest.len() && after.starts_with(',');
            STATES.iter().any(|state| {
                does.strip_prefix(state)
                    .is_some_and(|after| follows(after, false) && !told(after))
            })
        })
}

/// What is played, as read right after a verb.
struct Played<'a> {
    /// The words of `LINKS` before it.
    links: &'a str,
    /// Its noun, singular.
    word: &'a str,
    /// What follows it.
    rest: &'a str,
    /// Whether the noun is one of `PLAYED`, which says it alone.
    sure: bool,
}

impl Played<'_> {
    fn linked_by(&self, among: &[&str]) -> bool {
        self.links
            .split(|c: char| !c.is_alphanumeric())
            .any(|word| among.contains(&word))
    }

    fn rest_starts_with_after(&self) -> bool {
        let rest = self.rest.trim_start();
        AFTER.iter().any(|after| words_after(rest, after).is_some())
    }

    fn is_no_song(&self) -> bool {
        words_after(self.rest.trim_start(), "de")
            .is_some_and(|of| NO_SONG.contains(&first_word(of.trim_start())))
    }
}

/// What is played right after a verb; `None` when nothing is.
fn played(text: &str) -> Option<Played<'_>> {
    let after = skip(text, LINKS);
    let noun = first_word(after);
    let word = noun.strip_suffix(['s', 'x']).unwrap_or(noun);
    let sure = PLAYED.contains(&word);
    (sure || PLAYED_OR_NOT.contains(&word)).then(|| Played {
        links: &text[..text.len() - after.len()],
        word,
        rest: &after[noun.len()..],
        sure,
    })
}

/// Whether `rest` may follow a claim: its end, or `AFTER`; and, for what is
/// played for `sure`, a colon or `AFTER_PLAYED`.
fn follows(rest: &str, sure: bool) -> bool {
    let words = rest.trim_start();
    let ends = match words.chars().next() {
        None => true,
        Some(':') => sure,
        Some(first) => {
            !first.is_alphanumeric() && !['«', '"', '“', '-', '\'', '('].contains(&first)
        }
    };
    ends || AFTER
        .iter()
        .any(|after| words_after(words, after).is_some())
        || (sure && AFTER_PLAYED.contains(&first_word(words)))
}

/// Whether `rest`, still growing, may come to follow a claim.
fn may_follow(rest: &str) -> bool {
    let words = rest.trim_start();
    follows(rest, false) || AFTER.iter().any(|after| after.starts_with(words))
}

/// `sentence` without the word that may open it.
fn opening(sentence: &str) -> &str {
    let sentence = after_lead(sentence);
    LEADS
        .iter()
        .find_map(|lead| sentence.strip_prefix(lead)?.strip_prefix([',', ' ']))
        .map_or(sentence, str::trim_start)
}

/// `text` without the words of `among` it opens with; the last word stays
/// when it may still grow.
fn skip<'a>(text: &'a str, among: &[&str]) -> &'a str {
    let mut text = text.trim_start();
    loop {
        let word = first_word(text);
        let rest = &text[word.len()..];
        if word.is_empty() || rest.is_empty() || !among.contains(&word) {
            return text;
        }
        text = rest.trim_start_matches([' ', '\'']);
    }
}

fn first_word(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_alphanumeric());
    &text[..end.unwrap_or(text.len())]
}

fn last_word(text: &str) -> &str {
    text.trim_end()
        .rsplit(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default()
}

/// Whether `text` is one word at most, that may still grow.
fn is_open(text: &str) -> bool {
    first_word(text).len() == text.len()
}

/// What follows the whole `words` at the start of `text`.
fn words_after<'a>(text: &'a str, words: &str) -> Option<&'a str> {
    text.strip_prefix(words)
        .filter(|rest| !rest.chars().next().is_some_and(char::is_alphanumeric))
}

#[cfg(test)]
mod tests;
