//! What a request does to a timer that runs: a whole new length, or time
//! added to it or taken off.

use super::replace::{Amount, amounts, new_length_of};
use super::resize::{TYING, is_resizing, is_whole, resizes};
use super::scan::lengths;
use super::vocabulary::is_a_unit;
use super::words::words;

/// What a sentence asks of the length of a running timer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// A whole new length: « mets-le à dix minutes », « dans dix minutes ».
    Whole,
    /// A length added or taken off: « rajoute dix minutes ».
    Added,
    /// Time added or taken off, and no length: « prolonge le minuteur ».
    AddedUnsaid,
    /// A length alone, as the answer to a question: « dix minutes ».
    Length,
    /// None of these.
    Nothing,
}

/// Words that, right after a length or its number, say it is added: « cinq
/// minutes de plus », "five more minutes".
const MORE_TAILS: &[&[&str]] = &[
    &["de", "plus"],
    &["en", "plus"],
    &["plus", "tard"],
    &["en", "rab"],
    &["de", "rab"],
    &["de", "rallonge"],
    &["supplémentaires"],
    &["supplémentaire"],
    &["supplementaires"],
    &["supplementaire"],
    &["autres"],
    &["more"],
    &["extra"],
    &["additional"],
    &["later"],
    &["longer"],
];

/// Words that, there, say it is taken off: « cinq minutes de moins ».
const LESS_TAILS: &[&[&str]] = &[
    &["de", "moins"],
    &["en", "moins"],
    &["plus", "tôt"],
    &["plus", "tot"],
    &["plus", "court"],
    &["earlier"],
    &["shorter"],
    &["less"],
    &["off"],
];

/// Words that say it is added right before a length: "another five minutes",
/// « + 5 ».
const HEADS: &[&str] = &["another", "extra", "additional", "plus"];

/// Words that ask for more time or less.
const MORE_TIME: &[&[&str]] = &[
    &["plus", "de"],
    &["de", "plus"],
    &["en", "plus"],
    &["moins", "de"],
    &["de", "moins"],
    &["en", "moins"],
    &["more"],
    &["less", "time"],
];

/// Words that name a timer by when it rings: « celui qui sonne dans huit
/// minutes ».
const RINGING: &[&[&str]] = &[
    &["qui", "sonne"],
    &["that", "rings"],
    &["which", "rings"],
    &["1", "ringing"],
    &["1", "in"],
    &["celui", "dans"],
];

/// What `text` asks of the length of a running timer.
#[must_use]
pub(crate) fn change(text: &str) -> Change {
    let words = changed_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    change_of(&words)
}

/// The words of `text`, with « + » and « plus long » as « de plus », and a
/// first « - » as « moins ».
pub(super) fn changed_words(text: &str) -> Vec<String> {
    let text = text.to_lowercase().replace('+', " plus ");
    let text = match text.trim_start().strip_prefix('-') {
        Some(rest) if rest.trim_start().starts_with(|c: char| c.is_ascii_digit()) => {
            format!("moins {rest}")
        }
        _ => text,
    };
    // « Rajoute un peu de temps » gives no number.
    let text = text.replace("un peu ", " ");
    words(&text.replace("plus long", "de plus "))
}

/// [`change`], of its words.
pub(super) fn change_of(words: &[&str]) -> Change {
    let found = amounts(words);
    let resized = resizes(words);
    if found.iter().any(|amount| extra(words, amount).is_some()) {
        return Change::Added;
    }
    // « Mets un peu plus de temps » holds a « un », and no length.
    if found.is_empty() || asks_for_time(words) && !found.iter().any(Amount::is_a_length) {
        return if resized || asks_for_time(words) {
            Change::AddedUnsaid
        } else {
            Change::Nothing
        };
    }
    if new_length_of(words).is_some() {
        return Change::Whole;
    }
    let whole = |start: usize| is_whole(&words[..start]);
    // « Prolonge le minuteur de dix minutes jusqu'à vingt minutes »
    if found
        .iter()
        .any(|amount| words[..amount.start].ends_with(&["jusqu", "à"]))
    {
        return Change::Whole;
    }
    if resized && !found.iter().all(|amount| whole(amount.start)) {
        Change::Added
    } else if RINGING.iter().any(|phrase| holds(words, phrase)) {
        // « Celui qui sonne dans huit minutes »
        Change::Nothing
    } else if found.iter().any(|amount| whole(amount.start)) {
        Change::Whole
    } else {
        Change::Length
    }
}

/// Words that may stand between the word that adds and the length: « rajoute-moi
/// une heure », "push it back an hour".
const BETWEEN: &[&str] = &[
    "encore", "again", "moi", "me", "lui", "le", "la", "it", "un", "une", "a", "an", "juste",
    "just", "environ", "about", "aussi", "back", "my", "reminder", "au", "moins", "s", "il", "te",
    "plaît", "plait", "stp",
];

/// Whether `request` adds `said` or takes it off, and says so beside it:
/// « prolonge d'une heure », and not « repousse-le pour neuf heures ».
#[must_use]
pub(crate) fn is_tied(request: &str, said: &str) -> bool {
    let words = words(request);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let wanted = lengths(said).read;
    amounts(&words)
        .iter()
        .filter(|amount| {
            let length = amount.length_among(&words);
            length.is_some_and(|length| wanted == [length])
        })
        .any(|amount| {
            let before = words[..amount.start]
                .iter()
                .rfind(|word| !BETWEEN.contains(word));
            let tied = before.is_some_and(|word| TYING.contains(word) || is_resizing(word));
            extra(&words, amount).is_some() || tied && resizes(&words)
        })
}

/// Whether the words beside `amount` say it is taken off (`true`) or added
/// (`false`), if they do.
pub(super) fn extra(words: &[&str], amount: &Amount<'_>) -> Option<bool> {
    let after = &words[amount.end..];
    let after = &after[usize::from(is_a_unit(words, amount.end))..];
    let ends = |tails: &[&[&str]]| tails.iter().any(|tail| after.starts_with(tail));
    let before = &words[..amount.start];
    // « Take off five minutes », « -5 minutes »
    if ends(LESS_TAILS) || before.last() == Some(&"off") || before == ["moins"] {
        return Some(true);
    }
    let headed = match before {
        [.., before, head] => HEADS.contains(head) && *before != "au",
        [head] => HEADS.contains(head),
        [] => false,
    };
    (headed || ends(MORE_TAILS)).then_some(false)
}

/// How many of the first `words` say that what comes before is added or taken
/// off (`true`): « plus tôt », "longer".
pub(super) fn tail_at(words: &[&str]) -> Option<(usize, bool)> {
    [(MORE_TAILS, false), (LESS_TAILS, true)]
        .iter()
        .find_map(|(tails, less)| {
            let tail = tails.iter().find(|tail| words.starts_with(tail))?;
            Some((tail.len(), *less))
        })
}

/// Where `amount` starts and ends, with the words beside it that say it is
/// added or taken off.
pub(super) fn extra_span(words: &[&str], amount: &Amount<'_>) -> (usize, usize) {
    let unit = amount.end + usize::from(is_a_unit(words, amount.end));
    let tail = tail_at(&words[unit..]).map_or(0, |(taken, _)| taken);
    let unit = unit + tail;
    // "Five more minutes"
    let end = unit + usize::from(tail > 0 && is_a_unit(words, unit));
    let head = amount.start > 0
        && (HEADS.contains(&words[amount.start - 1])
            || ["off", "moins"].contains(&words[amount.start - 1])
                && extra(words, amount) == Some(true));
    (amount.start - usize::from(head), end)
}

/// Whether `words` ask for more time or less, with no length.
fn asks_for_time(words: &[&str]) -> bool {
    MORE_TIME.iter().any(|phrase| holds(words, phrase))
}

/// Whether `phrase` stands in `words`.
fn holds(words: &[&str], phrase: &[&str]) -> bool {
    words.windows(phrase.len()).any(|window| window == phrase)
}

#[cfg(test)]
mod tests {
    use super::{Change, change, is_tied};

    fn all(expected: Change, texts: &[&str]) {
        let wrong: Vec<_> = texts
            .iter()
            .map(|text| (text, change(text)))
            .filter(|(_, found)| *found != expected)
            .collect();
        assert!(wrong.is_empty(), "not {expected:?}: {wrong:#?}");
    }

    #[test]
    fn a_length_added_or_taken_off_is_no_whole_one() {
        all(
            Change::Added,
            &[
                "rajoute 5 minutes",
                "rajoute 5",
                "rajoute une heure",
                "rajoutes 5 minutes stp",
                "prolonge d'une heure",
                "prolonge d'une demi-heure",
                "prolonge le minuteur de cinq minutes",
                "prolonge le minuteur à pâtes de 5 minutes",
                "prolonge à nouveau de 5 minutes",
                "prolonge de 5 minutes le minuteur qui sonne à 18h30",
                "tu peux aider à prolonger le minuteur de 5 minutes",
                "réduis le minuteur des oeufs à la coque de 2 minutes",
                "réduis le minuteur 5 minutes",
                "enleve 5 minutes",
                "supprime 5 minutes du minuteur",
                "mets-le 5 minutes plus long",
                "5 minutes plus longtemps",
                "mets-lui 5 minutes en rab",
                "make the timer longer by 5 minutes",
                "coupe 5 minutes",
                "enlève 5 minutes",
                "ralonge de 5 minutes",
                "retarde le minuteur de 5 minutes",
                "ajoute au minuteur 5 minutes",
                "dix minutes de plus",
                "mets 5 minutes de plus",
                "passe-le 5 minutes plus tard",
                "5 minutes plus tôt",
                "5 minutes supplémentaires",
                "+5 minutes",
                "5 minutes de +",
                "5 minutes de rab",
                "give me 5 more minutes",
                "one more minute",
                "can i get five more minutes on the timer",
                "5 extra minutes",
                "another 5 minutes",
                "make it 5 minutes longer",
                "take 5 minutes off",
                "10 minutes later",
                "i want to extend the timer by 5 minutes",
                "add 5 minutes to the timer",
                "add to the timer 5 minutes",
                "prolonge le minuteur de 5 à 10 minutes",
                "réduis de 5 à 10 minutes",
            ],
        );
    }

    #[test]
    fn a_length_reached_or_set_is_a_whole_one() {
        all(
            Change::Whole,
            &[
                "réduis-le à cinq minutes",
                "réduis-le a 5 minutes",
                "reduis le minuteur a 5 min",
                "augmente le minuteur à 20 minutes",
                "reduce it to 5 minutes",
                "réduis le minuteur de 10 à 5 minutes",
                "repousse le rappel dans 10 minutes",
                "rappelle-moi plus tard, dans 10 minutes",
                "remind me later, in 10 minutes",
                "en fait mets 20 minutes",
                "enlève le minuteur de 10 minutes et mets-en un à 5 minutes",
                "prolonge le minuteur de 10 minutes jusqu'à 20 minutes",
                "rallonge le minuteur, mets 20 minutes",
                "en plus mets 20 minutes",
                "make it 5 minutes, no more",
                "passe le minuteur à 20 minutes, c'est pour ajouter les pâtes",
            ],
        );
    }

    #[test]
    fn a_length_alone_or_a_word_alone_says_no_more() {
        all(
            Change::Length,
            &[
                "20 minutes",
                "au plus 5 minutes",
                "finalement 20 minutes, j'ai rajouté des pommes de terre",
                "non, 20 minutes",
                "ajoute un minuteur de 10 minutes",
                "add a 5 minute timer",
                "encore 5 minutes",
            ],
        );
        all(
            Change::AddedUnsaid,
            &[
                "mets plus de temps",
                "Combien de plus ?",
                "prolonge le minuteur",
                "De combien veux-tu le prolonger ?",
            ],
        );
        all(
            Change::Nothing,
            &[
                "celui qui sonne dans 8 minutes",
                "the one that rings in 10 minutes",
                "the one ringing in 5 minutes",
                "the one in 5 minutes",
                "le premier",
                "oui",
                "C'est fait.",
            ],
        );
    }

    #[test]
    fn a_word_between_the_verb_and_the_hours_changes_nothing() {
        for (request, said) in [
            ("rajoute-moi une heure", "une heure"),
            ("rajoute-lui 2 heures", "2 heures"),
            ("rajoute au moins une heure", "une heure"),
            ("rajoute s'il te plaît une heure", "une heure"),
            ("push my reminder back an hour", "an hour"),
            ("delay my reminder 2 hours", "2 hours"),
            ("give me 2 more hours", "2 hours"),
            ("add one more hour", "one hour"),
        ] {
            assert!(is_tied(request, said), "{request}");
        }
    }

    #[test]
    fn hours_are_added_only_beside_the_word_that_adds() {
        for request in [
            "rajoute une heure",
            "prolonge d'une heure",
            "une heure de plus",
        ] {
            assert!(is_tied(request, "une heure"), "{request}");
        }
        for request in [
            "repousse le rappel pour 9h",
            "décale le rappel de 8h pour 9h",
            "repousse le rappel au lundi 9h",
            "repousse le rappel, 9h",
            "push my reminder to 9 hours",
        ] {
            assert!(!is_tied(request, "9h"), "{request}");
        }
    }
}
