//! The new length of a sentence that gives the old one too: « passe le
//! minuteur de dix à vingt minutes ».

use std::time::Duration;

use super::resize::{SETTING, is_resizing, is_whole};
use super::scan::lengths;
use super::sum::at_the_start;
use super::vocabulary::{CORRECTING, TIMERS, is_a_number, is_a_unit};
use super::words::words;

/// A length or a number alone, among the words of a sentence.
#[derive(Debug, Clone, Copy)]
pub(super) struct Amount<'a> {
    /// Where it starts.
    pub(super) start: usize,
    /// Where the words after it start.
    pub(super) end: usize,
    /// The length, unless it is a number alone.
    seconds: Option<u64>,
    /// Whether it may be an hour of the clock.
    pub(super) clock: bool,
    /// Its first word.
    pub(super) number: &'a str,
    /// Its unit, unless it is a number alone.
    pub(super) unit: Option<&'a str>,
}

impl Amount<'_> {
    /// Its length, unless it is a number alone.
    pub(super) fn length(&self) -> Option<Duration> {
        self.seconds.map(Duration::from_secs)
    }

    /// Its length among `words`, with a word before its unit or not: « two
    /// more hours ».
    pub(super) fn length_among(&self, words: &[&str]) -> Option<Duration> {
        self.length().or_else(|| {
            let sum = at_the_start(&[self.number, words.get(self.end + 1)?])?;
            Some(Duration::from_secs(sum.seconds))
        })
    }

    /// Whether it is no number alone.
    pub(super) const fn is_a_length(&self) -> bool {
        self.seconds.is_some()
    }

    /// Its length, a number alone counting in the unit of `other`.
    fn seconds(&self, other: &Self) -> Option<u64> {
        self.seconds
            .or_else(|| Some(at_the_start(&[self.number, other.unit?])?.seconds))
    }
}

/// Words between the old length and the new one, when a word changes it:
/// « change dix minutes en vingt ».
const LINKS: &[&str] = &["en", "par", "into", "with"];

/// Others, which may tell what the timer is for: they need a unit after them.
const UNIT_LINKS: &[&str] = &["sur", "pour", "for"];

/// Words between the two that are also those of a range, « 5 à 10 minutes ».
const ENDS: &[&str] = &["à", "to"];

/// How a word that changes a length into another starts. « Prolonge de 5 à 10
/// minutes » is a range.
const CHANGING: &[&str] = &[
    "pass",
    "transform",
    "règl",
    "regl",
    "chang",
    "rempla",
    "modifi",
    "réduis",
    "reduis",
    "augment",
    "switch",
    "replac",
    "reduc",
    "increas",
    "raccourc",
    "diminu",
    "baiss",
    "decreas",
    "shorten",
];

/// Those of [`CHANGING`] that only shorten.
const SHORTENING: &[&str] = &[
    "réduis", "reduis", "reduc", "raccourc", "diminu", "baiss", "decreas", "shorten",
];

/// Words before the old length: « de dix à vingt », "from ten to twenty".
const FROM: &[&str] = &["de", "d", "from"];

/// Words that take a length back, right before it.
const TAKEN_BACK: &[&[&str]] = &[
    &["pas"],
    &["not"],
    &["au", "lieu"],
    &["instead", "of"],
    &["à", "la", "place"],
    &["plutôt", "que"],
    &["rather", "than"],
];

/// Every length and number alone of `words`.
pub(super) fn amounts<'a>(words: &[&'a str]) -> Vec<Amount<'a>> {
    let mut found = Vec::new();
    let mut at = 0;
    while at < words.len() {
        let sum = at_the_start(&words[at..]);
        let taken = sum.as_ref().map_or(1, |sum| sum.taken);
        if sum.is_some() || is_a_number(words[at]) {
            found.push(Amount {
                start: at,
                end: at + taken,
                seconds: sum.map(|sum| sum.seconds),
                clock: sum.is_some_and(|sum| sum.of_the_clock),
                number: words[at],
                unit: (at..at + taken)
                    .find(|at| is_a_unit(words, *at))
                    .map(|at| words[at]),
            });
        }
        at += taken;
    }
    found
}

/// The length that `text` gives in place of another one it gives too, or
/// `None` when it does not give two so.
#[must_use]
pub(crate) fn new_length(text: &str) -> Option<Duration> {
    let words = words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    new_length_of(&words)
}

/// Whether `said` is the length `request` gives in place of another, or `None`
/// when it replaces none.
#[must_use]
pub(crate) fn is_the_new_length(request: &str, said: &str) -> Option<bool> {
    let new = new_length(request)?;
    Some(lengths(said).read == [new] || new_length(said) == Some(new))
}

/// [`new_length`], of its words.
pub(super) fn new_length_of(words: &[&str]) -> Option<Duration> {
    let found = amounts(words);
    let [first, second] = found.as_slice() else {
        return None;
    };
    let (old, new) = if is_taken_back(&words[..first.start]) {
        (first, second)
    } else if is_taken_back(&words[..second.start]) {
        // « Tu as mis dix minutes au lieu de quinze » asks for fifteen, and
        // may ask for nothing.
        if tells(&words[..first.start]) {
            return None;
        }
        (second, first)
    } else if is_replaced(words, first, second) {
        (first, second)
    } else {
        return None;
    };
    let resizes = words.iter().any(|word| is_resizing(word));
    if resizes && !is_whole(&words[..new.start]) {
        return None;
    }
    let (from, to) = (old.seconds(new)?, new.seconds(old)?);
    // « Réduis de 5 à 10 minutes » is a range.
    let shortens = holds(words, SHORTENING);
    (!shortens || to < from).then(|| Duration::from_secs(to))
}

/// Whether one of `words` starts as one of `starts`.
fn holds(words: &[&str], starts: &[&str]) -> bool {
    words
        .iter()
        .any(|word| starts.iter().any(|start| word.starts_with(start)))
}

/// Whether the words `before` a length tell what Jarvis did, and ask nothing.
fn tells(before: &[&str]) -> bool {
    before.first() == Some(&"you")
        || before
            .iter()
            .any(|word| ["as", "est", "était", "why", "pourquoi", "is", "was"].contains(word))
}

/// Whether the words `before` a length take it back: « pas dix minutes ».
fn is_taken_back(before: &[&str]) -> bool {
    let end = before
        .iter()
        .rposition(|word| !["de", "d", "des", "les", "the"].contains(word))
        .map_or(0, |last| last + 1);
    TAKEN_BACK
        .iter()
        .any(|phrase| before[..end].ends_with(phrase))
}

/// Whether `new` replaces `old`, given before it.
fn is_replaced(words: &[&str], old: &Amount<'_>, new: &Amount<'_>) -> bool {
    let between = &words[old.end..new.start];
    if between
        .iter()
        .any(|word| CORRECTING.contains(word) || SETTING.contains(word))
    {
        return true;
    }
    let Some(link) = between.last() else {
        return false;
    };
    let before = &words[..old.start];
    let changing = holds(before, CHANGING);
    // « Mets le minuteur de dix minutes à vingt », and not « mets un minuteur
    // de dix à vingt minutes ».
    let known = !before.iter().any(|word| is_resizing(word))
        && before.windows(2).any(|pair| {
            ["le", "la", "mon", "the", "my"].contains(&pair[0]) && TIMERS.contains(&pair[1])
        });
    let from = before.last().is_some_and(|word| FROM.contains(word));
    let named = between.first().is_some_and(|word| TIMERS.contains(word));
    (LINKS.contains(link) || UNIT_LINKS.contains(link) && new.unit.is_some()) && changing
        || ENDS.contains(link) && ((changing || known) && from || changing && named)
}

#[cfg(test)]
mod tests {
    use super::is_the_new_length;

    #[test]
    fn the_new_length_passes_and_the_old_one_does_not() {
        for request in [
            "change le minuteur de 10 minutes en 20 minutes",
            "remplace 10 minutes par 20",
            "passe de 10 à 20 minutes",
            "passe de 10 minutes à 20 minutes",
            "passe le minuteur de 10 a 20 minutes",
            "passe le minuteur de dix à vingt minutes",
            "mets le minuteur de 10 minutes à 20",
            "le minuteur de 10 minutes, passe-le à 20 minutes",
            "change le minuteur de 10 minutes, mets plutôt 20",
            "pas 10 minutes, 20",
            "20 minutes, pas 10 minutes",
            "mets 10 minutes, enfin non, 20 minutes",
            "20 au lieu de 10 minutes",
            "règle le minuteur de 10 minutes sur 20 minutes",
            "change mon minuteur de 10 minutes pour 20 minutes",
            "20 minutes au lieu de 10 minutes",
            "au lieu de 10 minutes mets 20 minutes",
            "mets 20 minutes à la place des 10 minutes",
            "change the timer from 10 minutes to 20 minutes",
            "change the 10 minute timer to 20",
            "make it 20 instead of 10 minutes",
            "instead of 10 minutes make it 20 minutes",
            "Je le passe de 10 à 20 minutes ?",
        ] {
            for (said, passes) in [
                ("20 minutes", true),
                ("10 minutes", false),
                ("30 minutes", false),
            ] {
                let found = is_the_new_length(request, said);
                assert_eq!(found, Some(passes), "{request}: {said}");
            }
            assert_eq!(is_the_new_length(request, request), Some(true), "{request}");
        }
        let halved = "passe d'une heure à une demi-heure";
        assert_eq!(is_the_new_length(halved, "une demi-heure"), Some(true));
        assert_eq!(is_the_new_length(halved, "une heure"), Some(false));
    }

    #[test]
    fn a_range_replaces_nothing() {
        for request in [
            "mets un minuteur de 10 à 20 minutes",
            "10 à 20 minutes",
            "mets plutôt 10 à 20 minutes",
            "passe le minuteur à 10 à 20 minutes",
            "prolonge le minuteur de 10 à 20 minutes",
            "réduis le minuteur de 10 à 20 minutes",
            "10 ou 20 minutes",
            "change le minuteur de 20 minutes pour 2 pizzas",
            "tu as mis 20 minutes au lieu de 10 minutes",
            "you set 20 minutes instead of 10",
            "20 minutes",
            "20 minutes, pas plus",
            "change le minuteur de 5 minutes en 10 ou 20 minutes",
            "add 20 minutes instead of 10",
        ] {
            assert_eq!(is_the_new_length(request, "20 minutes"), None, "{request}");
        }
    }
}
