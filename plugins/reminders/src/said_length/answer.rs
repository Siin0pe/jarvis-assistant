//! What a short sentence says beside the one before it: « prolonge-le », « De
//! combien ? », « cinq minutes », or « non, plutôt cinq ».

use std::time::Duration;

use super::change::{Change, change_of, changed_words, tail_at};
use super::read::{SaidLength, names_a_timer, read};
use super::replace::amounts;
use super::resize::{is_resizing, only_adds_or_removes};
use super::shift::{are_understood, direction, whole_length};
use super::sum::at_the_start;
use super::unit::Unit;
use super::vocabulary::{TIMERS, is_a_number};

/// Words that say an addition is of time: « rajoute du temps », and not
/// « ajoute des pâtes ».
const OF_TIME: &[&str] = &[
    "temps", "time", "minutes", "minute", "plus", "moins", "more", "less",
];

/// Articles before what is added.
const ARTICLES: &[&str] = &[
    "des", "du", "de", "la", "le", "les", "1", "un", "une", "a", "some",
];

/// Whether `text` asks for more time or less on a reminder that is there, and
/// does not say how much: « prolonge le minuteur », « rajoute du temps », and
/// not « ajoute un minuteur en plus ».
#[must_use]
pub(crate) fn lacks_a_length(text: &str) -> bool {
    let words = changed_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if change_of(&words) != Change::AddedUnsaid {
        return false;
    }
    let adds = |word: &&str| only_adds_or_removes(word);
    if words.iter().any(|word| is_resizing(word) && !adds(word)) {
        return true;
    }
    let about = |word: &str| TIMERS.contains(&word) || OF_TIME.contains(&word);
    let new = words
        .windows(2)
        .any(|pair| ["1", "un", "une", "a"].contains(&pair[0]) && TIMERS.contains(&pair[1]));
    // « Ajoute-les » has no word after its article.
    let other = words
        .windows(2)
        .any(|pair| ARTICLES.contains(&pair[0]) && !about(pair[1]));
    !new && (words.iter().any(|word| about(word)) || !other)
}

/// Whether `text`, which gives no length, takes time off (`true`) or adds some
/// (`false`): « raccourcis le minuteur », « décale-le plus tôt ». `None` when
/// it does neither for sure.
#[must_use]
pub(crate) fn takes_time_off(text: &str) -> Option<bool> {
    let words = changed_words(text);
    let mut left: Vec<&str> = words.iter().map(String::as_str).collect();
    if !lacks_a_length(text) {
        return None;
    }
    let mut extra = None;
    for at in 0..left.len() {
        // « Plus de temps » is « de plus » said the other way.
        let turned = match left[at..] {
            ["plus", "de", ..] => Some((2, false)),
            ["moins", "de", ..] => Some((2, true)),
            _ => tail_at(&left[at..]),
        };
        if let Some((taken, less)) = turned {
            if extra.is_some_and(|extra| extra != less) {
                return None;
            }
            extra = Some(less);
            left[at..at + taken].fill("");
        }
    }
    let mut verbs = (0..left.len()).filter(|at| is_resizing(left[*at]));
    let (verb, None) = (verbs.next(), verbs.next()) else {
        return None;
    };
    let way = direction(verb.map(|at| left[at]), extra)?;
    are_understood(&left, verb).then_some(way)
}

/// The length `text` answers with, to a question about one: « une heure » is no
/// hour of the clock there, « 9h30 » still is.
#[must_use]
pub(crate) fn answered_length(text: &str) -> Option<Duration> {
    whole_length(text).or_else(|| {
        let words = changed_words(text);
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let found = amounts(&words);
        let [only] = found.as_slice() else {
            return None;
        };
        let left = [&words[..only.start], &words[only.end..]].concat();
        let clock = only
            .unit
            .is_some_and(|unit| ["h", "hr", "hrs"].contains(&unit));
        (!clock && change_of(&words) == Change::Length && are_understood(&left, None))
            .then(|| only.length())
            .flatten()
    })
}

/// Words that start the name of a reminder: « celui des pâtes ».
const NAME_LEADS: &[&str] = &[
    "le", "la", "les", "l", "celui", "celle", "du", "des", "de", "d", "au", "aux", "à", "mon",
    "ma", "the", "my", "pour", "rappel", "reminder",
];

/// Words that give another answer than a name, or more than one.
const NO_ANSWER: &[&str] = &[
    "non",
    "no",
    "mais",
    "but",
    "plutôt",
    "plutot",
    "rather",
    "fait",
    "finalement",
    "actually",
    "pas",
    "not",
    "et",
    "and",
    "enfin",
    "pardon",
    "annule",
    "annuler",
    "cancel",
    "euh",
    "sauf",
];

/// Single words that answer something else than « Lequel ? ».
const YES_OR_NONE: &[&str] = &[
    "oui", "yes", "ouais", "ok", "stop", "merci", "thanks", "rien", "nothing", "aucun", "aucune",
    "none", "laisse", "tous", "toutes", "all", "attends", "wait", "quoi", "what", "bonjour",
];

/// Whether `text` only names a reminder, as the answer to « Lequel ? »: « le
/// minuteur de vingt minutes », and not « le riz, mais dix minutes ».
#[must_use]
pub(crate) fn names_one(text: &str) -> bool {
    let words = changed_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let answers =
        |word: &str| NO_ANSWER.contains(&word) || YES_OR_NONE.contains(&word) || is_resizing(word);
    if let [word] = words.as_slice()
        && !is_a_number(word)
        && word.chars().all(char::is_alphabetic)
    {
        return !answers(word);
    }
    let [first, .., last] = words.as_slice() else {
        return false;
    };
    let found = amounts(&words);
    let named = found.iter().all(|amount| {
        words[..amount.start].last().is_none_or(|before| {
            ["de", "d", "le", "la", "à", "the"].contains(before) || {
                // « Le minuteur vingt minutes »
                TIMERS.contains(before)
            }
        })
    });
    let starts = NAME_LEADS.contains(first)
        || TIMERS.contains(first)
        || is_a_number(first) && !found.is_empty();
    named
        && found.len() < 2
        && starts
        && !last.is_empty()
        && !words
            .iter()
            .any(|word| NO_ANSWER.contains(word) || is_resizing(word))
}

/// Words that take back the length said just before.
const CORRECTING: &[&str] = &[
    "non",
    "no",
    "plutôt",
    "plutot",
    "finalement",
    "fait",
    "pardon",
    "mets",
    "met",
    "passe",
    "make",
    "actually",
    "instead",
    "rather",
];

/// Words that may stand beside them and the number, and name nothing else:
/// « mets le rappel pour quatorze » is an hour of another reminder.
const BESIDE_A_NUMBER: &[&str] = &[
    "ah", "oh", "euh", "heu", "mais", "en", "moi", "it", "stp", "svp", "s", "il", "te", "plaît",
    "plait", "please", "jarvis", "merci", "je", "voulais", "dire",
];

/// The length of `text`, a number alone that corrects the timer asked for
/// `before`, in minutes or in seconds as that one: « un minuteur de dix
/// minutes », « non, plutôt cinq ». After « une heure », « plutôt trente » may
/// be minutes: it is asked.
#[must_use]
pub(crate) fn corrected_length(text: &str, before: &str) -> Option<Duration> {
    let words = changed_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let [number] = amounts(&words)[..] else {
        return None;
    };
    let mut beside = [&words[..number.start], &words[number.end..]].concat();
    let corrects = beside.iter().any(|word| CORRECTING.contains(word));
    beside.retain(|word| !CORRECTING.contains(word) && !BESIDE_A_NUMBER.contains(word));
    if !corrects || !beside.is_empty() || number.unit.is_some() {
        return None;
    }
    let set = changed_words(before);
    let set: Vec<&str> = set.iter().map(String::as_str).collect();
    // « Combien reste-t-il au minuteur de dix minutes » sets none.
    let one = set
        .windows(2)
        .any(|pair| ["1", "un", "une", "a"].contains(&pair[0]) && TIMERS.contains(&pair[1]));
    let sets =
        (one || names_a_timer(before)) && matches!(change_of(&set), Change::Whole | Change::Length);
    let found = amounts(&set);
    // « Un minuteur » is no number.
    let mut asked = found
        .iter()
        .filter(|amount| amount.number != "1" || amount.unit.is_some());
    let (first, None) = (asked.next()?, asked.next()) else {
        return None;
    };
    let unit = first.unit?;
    let short = matches!(Unit::of(unit), Some(Unit::Minute | Unit::Second));
    if !sets || !short || !matches!(read(before, true), Some(SaidLength::Of(_))) {
        return None;
    }
    let sum = at_the_start(&[number.number, unit])?;
    Some(Duration::from_secs(sum.seconds))
}

/// Words that may stand beside a length and add nothing to it.
const BESIDE_A_LENGTH: &[&str] = &[
    "de",
    "d",
    "et",
    "demi",
    "demie",
    "quart",
    "quarts",
    "dizaine",
    "quinzaine",
    "vingtaine",
    "trentaine",
    "petite",
    "petites",
    "bonne",
    "bonnes",
    "encore",
    "juste",
    "environ",
    "peu",
    "près",
    "à",
    "oui",
    "ok",
    "allez",
    "bah",
    "ben",
    "bon",
    "alors",
    "disons",
    "mettons",
    "coup",
    "du",
    "a",
    "an",
    "and",
    "half",
    "quarter",
    "by",
    "about",
    "yes",
    "for",
    "pour",
    "pendant",
];

/// Whether `text` gives a length and says nothing else: « euh, cinq minutes
/// stp », and not « pâtes dix minutes ».
#[must_use]
pub(crate) fn says_only_a_length(text: &str) -> bool {
    changed_words(text).iter().all(|word| {
        let word = word.as_str();
        word.contains(|c: char| c.is_ascii_digit())
            || is_a_number(word)
            || Unit::of(word).is_some()
            || BESIDE_A_LENGTH.contains(&word)
            || BESIDE_A_NUMBER.contains(&word)
            || CORRECTING.contains(&word)
    })
}

/// Whether `text` holds no number and no length.
#[must_use]
pub(crate) fn mentions_none(text: &str) -> bool {
    let words = changed_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    amounts(&words).is_empty()
}

/// Whether `text` holds `length`, or its number alone: « rajoute cinq minutes,
/// non dix » holds ten minutes.
#[must_use]
pub(crate) fn mentions(text: &str, length: Duration) -> bool {
    let words = changed_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    amounts(&words).iter().any(|amount| {
        amount.length_among(&words) == Some(length)
            || amount.length().is_none()
                && ["secondes", "minutes", "heures"].iter().any(|unit| {
                    at_the_start(&[words[amount.start], unit])
                        .is_some_and(|sum| Duration::from_secs(sum.seconds) == length)
                })
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{
        answered_length, corrected_length, lacks_a_length, mentions, names_one, says_only_a_length,
        takes_time_off,
    };

    #[test]
    fn a_request_with_no_length_gives_its_direction_or_none() {
        for (text, less) in [
            ("prolonge le minuteur", Some(false)),
            ("prolonge le minuteur des pâtes", Some(false)),
            ("rallonge-le stp", Some(false)),
            ("mets plus de temps", Some(false)),
            ("i need more time", Some(false)),
            ("raccourcis le minuteur", Some(true)),
            ("mets moins de temps", Some(true)),
            ("décale le rappel plus tôt", Some(true)),
            ("décale-le plus tard", Some(false)),
            ("push the reminder earlier", Some(true)),
            ("raccourcis le minuteur, non prolonge-le", None),
            ("avance ou repousse le rappel", None),
            ("ne prolonge pas le minuteur", None),
            ("rallonge le plus ou moins", None),
            ("rajoute un peu moins de temps", None),
            ("rajoute du temps mais pas moins", None),
            ("prolonge le minuteur et raccourcis l'autre", None),
            ("mets-le à 5 minutes", None),
        ] {
            assert_eq!(takes_time_off(text), less, "{text}");
        }
    }

    #[test]
    fn a_length_with_a_name_says_more_than_a_length() {
        for text in [
            "5 minutes",
            "euh de 5 minuttes stp",
            "une petite dizaine de minutes",
            "une heure et demie",
            "1h30",
            "mets 5 minutes",
            "une demi-heure",
            "non, 10 minutes",
        ] {
            assert!(says_only_a_length(text), "{text}");
        }
        for text in [
            "pâtes 10 minutes",
            "dentiste demain 9 heures",
            "réunion 14h",
        ] {
            assert!(!says_only_a_length(text), "{text}");
        }
    }

    #[test]
    fn what_is_added_is_time() {
        for text in [
            "prolonge",
            "rajoute du temps",
            "ajoute-les",
            "de plus",
            "enlève un peu de temps",
        ] {
            assert!(lacks_a_length(text), "{text}");
        }
        for text in [
            "ajoute un minuteur en plus",
            "ajoute un minuteur",
            "ajoute des pâtes à la liste",
            "ajoute du lait",
            "rajoute 5 minutes",
            "oui",
        ] {
            assert!(!lacks_a_length(text), "{text}");
        }
    }

    #[test]
    fn an_answer_gives_a_length_or_names_a_reminder() {
        for (text, minutes) in [("5 minutes", 5), ("une heure", 60), ("2 heures stp", 120)] {
            assert_eq!(answered_length(text), Some(Duration::from_mins(minutes)));
        }
        assert_eq!(answered_length("5 à 10 minutes"), None);
        assert_eq!(answered_length("à 9h"), None);
        assert_eq!(answered_length("9h30"), None);
        for text in [
            "le premier",
            "le minuteur de 20 minutes",
            "celui de 20 minutes",
            "celui des pâtes",
            "20 minutes",
            "le 20 minutes",
            "les pâtes",
            "riz",
        ] {
            assert!(names_one(text), "{text}");
        }
        for text in [
            "le riz, mais 10 minutes",
            "le riz, 10 minutes",
            "oui",
            "stop",
            "celui des pâtes, non 2 minutes",
            "aucun",
            "annule",
            "laisse tomber",
            "non en fait annule",
            "supprime le minuteur",
            "il est quelle heure",
        ] {
            assert!(!names_one(text), "{text}");
        }
    }

    #[test]
    fn a_number_alone_takes_the_unit_it_corrects() {
        let ten = "mets un minuteur de dix minutes";
        for (text, before, length) in [
            ("non, plutôt cinq", ten, Some(Duration::from_mins(5))),
            ("non 5", ten, Some(Duration::from_mins(5))),
            ("mets plutôt 15", ten, Some(Duration::from_mins(15))),
            (
                "en fait 5 stp",
                "minuteur 10 min",
                Some(Duration::from_mins(5)),
            ),
            ("plutôt 45", "un minuteur d'une demi-heure", None),
            (
                "plutôt 5",
                "un minuteur d'une dizaine de minutes",
                Some(Duration::from_mins(5)),
            ),
            ("non, plutôt à cinq", ten, None),
            ("cinq", ten, None),
            ("non, plutôt trois", "un minuteur de deux heures", None),
            ("non, ajoute cinq", ten, None),
            ("finalement enlève 2", ten, None),
            ("en fait encore 5", ten, None),
            ("mets le rappel du dentiste pour 14", ten, None),
            ("mets le réveil 7", ten, None),
            ("mets le 7", ten, None),
            (
                "non, plutôt cinq",
                "supprime un minuteur de dix minutes",
                None,
            ),
            (
                "non, plutôt cinq",
                "supprime le minuteur de dix minutes",
                None,
            ),
            (
                "non, plutôt cinq",
                "combien reste-t-il au minuteur de dix minutes",
                None,
            ),
            ("rajoute cinq", ten, None),
            ("non, plutôt cinq", "un minuteur", None),
            ("non, plutôt cinq", "rappelle-moi à 10 heures", None),
            ("non, plutôt cinq", "rajoute 10 minutes au minuteur", None),
            ("non, plutôt cinq", "un minuteur de 1h30", None),
            ("non, plutôt cinq heures", ten, None),
            ("non, plutôt cinq", "j'ai acheté dix pommes", None),
        ] {
            assert_eq!(corrected_length(text, before), length, "{before} / {text}");
        }
    }

    #[test]
    fn a_length_taken_back_is_still_held() {
        let ten = Duration::from_mins(10);
        for text in ["rajoute 5 minutes, non 10", "rajoute 5, non 10 minutes"] {
            assert!(mentions(text, ten), "{text}");
        }
        assert!(!mentions("rajoute 5 minutes", ten));
    }
}
