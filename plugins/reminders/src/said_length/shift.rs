//! How much a request adds to a timer or takes off, and the whole new length
//! it gives: only when nothing in it can be read another way.

use std::fmt;
use std::time::Duration;

use super::change::{Change, change_of, changed_words, extra, extra_span};
use super::neutral::is_neutral;
use super::read::{SaidLength, read};
use super::replace::{Amount, amounts, new_length_of};
use super::resize::{
    SETTING, cancels, is_resizing, is_whole, lengthens, only_adds_or_removes, takes_off,
};
use super::vocabulary::{NEGATIONS, OF_LINKS, REACHES, TIMERS};
use super::{en, fr};
use crate::heard::heard;

/// A word understood only beside another, what may stand before it, and after.
type Bound = (
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

heard! {
    /// What stands for a timer: « celui de dix minutes ».
    STANDING_FOR: &'static str;
    /// « De », between a timer and the length that names it.
    OF_NAMED: &'static str;
    /// The names of a reminder.
    REMINDERS: &'static str;
    /// The other names of a reminder that rings.
    WAKE_UPS: &'static str;
    /// How a verb ends that tells what was done: « rajouté ».
    DONE_ENDINGS: &'static str;
    /// What makes a verb the act of something else: « le four rajoute ».
    SUBJECTS: &'static str;
    /// What follows a verb that adds to a timer: « ajoute au minuteur ».
    TOWARDS: &'static str;
    /// What tells of a delay and asks for none: « retard de 5 minutes ».
    LATE: &'static str;
    /// How a verb starts whose amount is not said: « double ».
    DOUBLING: &'static str;
    /// Verbs that take time off, or add what follows: "take five more".
    EITHER_TAKING: &'static str;
    /// How such a verb starts: « avance-le de cinq minutes plus tard ».
    EITHER_TAKING_STARTS: &'static str;
    /// The word before an amount: « prolonge d'une heure ».
    AMOUNT_LINKS: &'static str;
    /// « De », right before an amount.
    OF: &'static str;
    /// Articles before that « de »: « le de ».
    OF_ARTICLES: &'static str;
    /// Words understood only beside another: itself, what may stand before it, and after.
    BOUND: Bound;
    /// What tells what a length is for, once the length is said.
    AFTER_THE_LENGTH: &'static str;
    /// Articles before the name of a reminder.
    DEFINITE_ARTICLES: &'static str;
}

/// Time added to a timer, or taken off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shift {
    /// Whether it is taken off.
    pub(crate) less: bool,
    /// How much.
    pub(crate) length: Duration,
}

/// Written as the user would say it, for [`shift`] to read again.
impl fmt::Display for Shift {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let verb = if self.less {
            fr::REMOVE_VERB
        } else {
            fr::ADD_VERB
        };
        write!(f, "{verb} {}", in_words(self.length))
    }
}

/// `length` in words that are read again as the same length: « 90 minutes ».
#[must_use]
pub(crate) fn in_words(length: Duration) -> String {
    let seconds = length.as_secs();
    if seconds == 60 {
        return format!("1 {}", fr::ONE_MINUTE);
    }
    if seconds.is_multiple_of(60) {
        format!("{} {}", seconds / 60, fr::MINUTES)
    } else {
        format!("{seconds} {}", fr::SECONDS)
    }
}

heard! {
    /// Words that may stand beside the length and the word that adds it, besides
    /// the neutral ones, and leave them as they are.
    BESIDE: &'static str;

    /// Words between two lengths that make them a range, or the second one a goal:
    /// « de cinq à dix minutes ».
    JOINING: &'static str;

    /// Articles right before the length that names a timer: « le dix minutes ».
    LEADING: &'static str;

    /// Neutral words that tell what was done, or stand for another reminder.
    TELLING: &'static str;

    /// Words that announce the name of a reminder: « le minuteur des pâtes ».
    NAMING: &'static str;

    /// Words that are no name there: a day, an hour, or what else is changed.
    NO_NAMES: &'static str;

    /// Verbs that push a time either way: « décale-le cinq minutes plus tôt ».
    EITHER_WAY: &'static str;

    /// Words that may stand between a verb that adds or cancels and the length it
    /// takes: « enlève-moi cinq minutes ». « Enlève celui de dix minutes » names
    /// a timer.
    DIRECT: &'static str;
}

/// How much `text` adds or takes off, or `None` when it does not, or when that
/// may be read another way. Each of its words has to be understood: « tu as
/// rajouté cinq minutes de trop » and « à demain, une heure plus tard » are
/// something else.
#[must_use]
pub(crate) fn shift(text: &str) -> Option<Shift> {
    let words = changed_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if change_of(&words) != Change::Added {
        return None;
    }
    let found = amounts(&words);
    // « Rajoute cinq minutes au minuteur de dix minutes »
    let names = |amount: &Amount<'_>| {
        let timer = |word: &str| TIMERS.contains(&word) || STANDING_FOR.contains(&word);
        matches!(&words[..amount.start], [.., named, of] if timer(named) && OF_NAMED.contains(of))
            && found.len() > 1
            && !words
                .get(amount.end)
                .is_some_and(|word| JOINING.contains(word))
    };
    let mut moved = found.iter().filter(|amount| !names(amount));
    let (amount, None) = (moved.next()?, moved.next()) else {
        return None;
    };
    // « De cinq à dix minutes », « prolonge le dix minutes », "the ten minute timer"
    let before = words[..amount.start].last();
    let of_a_timer = words
        .get(amount.end)
        .is_some_and(|word| TIMERS.contains(word) || REMINDERS.contains(word));
    if of_a_timer || before.is_some_and(|word| JOINING.contains(word) || LEADING.contains(word)) {
        return None;
    }
    let length = amount.length_among(&words)?;
    let (start, end) = extra_span(&words, amount);
    let mut left = words.clone();
    // What is left of the lengths says nothing by itself.
    for named in found.iter().filter(|amount| names(amount)) {
        left[named.start..named.end].fill("");
    }
    left[start..end].fill("");
    let mut verbs = (0..left.len()).filter(|at| is_resizing(left[*at]));
    let (verb, None) = (verbs.next(), verbs.next()) else {
        return None;
    };
    if !are_understood(&left, verb) || verb.is_some_and(|verb| !acts(&words, verb, amount)) {
        return None;
    }
    let less = direction(verb.map(|at| words[at]), extra(&words, amount))?;
    let certain = !amount.clock
        || extra(&words, amount).is_some()
        || verb.is_some_and(|verb| gives_an_amount(&words, verb, amount));
    certain.then_some(Shift { less, length })
}

/// Whether the verb at `verb` is asked to act on `amount`: « le four retarde de
/// cinq minutes » and « enlève le rappel de dix minutes » are something else.
fn acts(words: &[&str], verb: usize, amount: &Amount<'_>) -> bool {
    let word = words[verb];
    // « C'est rajouté, cinq minutes »; alone, « rajouté » is « rajouter ».
    let done = verb > 0 && DONE_ENDINGS.iter().any(|end| word.ends_with(end));
    // « Tu peux le prolonger » has no subject of its own.
    let subject = verb > 1 && words[..verb - 1].iter().any(|word| SUBJECTS.contains(word));
    let between = words.get(verb + 1..amount.start).unwrap_or_default();
    // « Ajoute au minuteur cinq minutes »
    let to_one = between.first().is_some_and(|word| TOWARDS.contains(word));
    let direct = !(only_adds_or_removes(word) || cancels(word))
        || to_one
        || between.iter().all(|word| DIRECT.contains(word));
    // « Prolonge celui de dix minutes » names it.
    let direct = direct && !between.iter().any(|word| STANDING_FOR.contains(word));
    !LATE.contains(&word) && !done && !subject && direct
}

/// Whether time is taken off, for what the verb and the words beside the
/// length say, unless they say two things.
pub(super) fn direction(verb: Option<&str>, extra: Option<bool>) -> Option<bool> {
    let Some(verb) = verb else {
        return extra;
    };
    let either = EITHER_WAY.iter().any(|start| verb.starts_with(start));
    // « Double le minuteur de dix minutes » names it.
    if DOUBLING.iter().any(|start| verb.starts_with(start)) {
        return None;
    }
    match (takes_off(verb), extra) {
        // "Take five more minutes", « avance-le de cinq minutes plus tard »
        (true, Some(false))
            if EITHER_TAKING.contains(&verb)
                || EITHER_TAKING_STARTS
                    .iter()
                    .any(|start| verb.starts_with(start)) =>
        {
            None
        }
        // « Enlève encore cinq minutes de plus » still takes off.
        (true, _) => Some(true),
        (false, Some(true)) => either.then_some(true),
        (false, _) => Some(false),
    }
}

/// Whether hours after the verb at `verb` are an amount, and none of the
/// clock: « prolonge de deux heures », and not « décale-le, neuf heures ».
fn gives_an_amount(words: &[&str], verb: usize, amount: &Amount<'_>) -> bool {
    let Some(between) = words.get(verb + 1..amount.start) else {
        return false;
    };
    let named = between
        .iter()
        .any(|word| REMINDERS.contains(word) || WAKE_UPS.contains(word));
    only_adds_or_removes(words[verb])
        || between
            .last()
            .is_some_and(|word| AMOUNT_LINKS.contains(word))
        || lengthens(words[verb]) && !named
        || matches!(between, [of] if OF.contains(of))
        || matches!(between, [article, of] if OF_ARTICLES.contains(article) && OF.contains(of))
        || matches!(between, [.., timer, of] if TIMERS.contains(timer) && OF.contains(of))
}

/// Whether each word of `words`, with nothing left of the lengths, leaves the
/// change as it is, but the one at `verb`: names of reminders do.
pub(super) fn are_understood(words: &[&str], verb: Option<usize>) -> bool {
    let before = |at: usize| if at > 0 { words[at - 1] } else { "" };
    let after = |at: usize| words.get(at + 1).copied().unwrap_or_default();
    // « Au moins cinq minutes », « s'il te plaît », « il me faut », « j'ai
    // besoin de », « est-ce que »
    let beside = |at: usize| {
        BOUND
            .iter()
            .find(|(word, ..)| *word == words[at])
            .map(|(_, lead, next)| lead.contains(&before(at)) || next.contains(&after(at)))
    };
    (0..words.len()).all(|at| match words[at] {
        "" => true,
        // « Rajoute cinq minutes... non »
        word if NEGATIONS.contains(&word) => !words[..at].contains(&""),
        // « Cinq minutes pour les pâtes », and not « pour une réunion de cinq
        // minutes », which are its own.
        word if AFTER_THE_LENGTH.contains(&word) => words[..at].contains(&""),
        word => beside(at).unwrap_or_else(|| {
            verb == Some(at)
                || !(NO_NAMES.contains(&word) || TELLING.contains(&word))
                    && (BESIDE.contains(&word) || is_neutral(word) || is_a_name(words, at))
        }),
    })
}

/// Whether the word at `at` names a reminder: « le rappel du dentiste », and
/// not « dix minutes de marche ».
fn is_a_name(words: &[&str], at: usize) -> bool {
    let word = words[at];
    let mut before = at;
    while before > 0 && DEFINITE_ARTICLES.contains(&words[before - 1]) {
        before -= 1;
    }
    let introduced = before > 1
        && NAMING.contains(&words[before - 1])
        && !(words[before - 2].is_empty() && OF_LINKS.contains(&words[before - 1]));
    introduced
        && word.chars().all(char::is_alphabetic)
        && word.chars().count() > 2
        && !NO_NAMES.contains(&word)
        && !is_resizing(word)
        && !SETTING.contains(&word)
}

/// The whole length `text` gives, or `None` when it gives none or when that
/// may be read another way: an hour of the clock, « encore cinq minutes », or
/// « le minuteur de dix minutes », which names one.
#[must_use]
pub(crate) fn whole_length(text: &str) -> Option<Duration> {
    let words = changed_words(text);
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    if !matches!(change_of(&words), Change::Whole | Change::Length)
        || words.iter().any(|word| NOT_WHOLE.contains(word))
    {
        return None;
    }
    let found = amounts(&words);
    if found.iter().any(|amount| amount.clock) {
        return None;
    }
    let [only] = found.as_slice() else {
        return new_length_of(&words);
    };
    let before = &words[..only.start];
    let set = is_whole(before) || !words.iter().any(|word| TIMERS.contains(word));
    // « Mets le minuteur des pâtes à cinq minutes »
    let named = || {
        let mut left = words.clone();
        left[only.start..only.end].fill("");
        let verb = words.iter().position(|word| is_resizing(word));
        before.last().is_some_and(|word| REACHES.contains(word)) && are_understood(&left, verb)
    };
    let understood = matches!(
        read(text, true),
        Some(SaidLength::Of(_) | SaidLength::OrClock { .. })
    ) || named();
    only.length().filter(|_| set && understood)
}

heard! {
    /// Words beside a length that keep it from being the whole new one, or tell of
    /// more than one change.
    NOT_WHOLE: &'static str;
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{Shift, in_words, shift, whole_length};

    /// `minutes`, taken off when negative.
    fn by(minutes: i64) -> Shift {
        Shift {
            less: minutes < 0,
            length: Duration::from_secs(minutes.unsigned_abs() * 60),
        }
    }

    #[test]
    fn a_shift_is_read_with_its_direction() {
        for (text, minutes) in [
            ("rajoute 5 minutes", 5),
            ("rajoute-moi un quart d'heure", 15),
            ("rajoute une heure", 60),
            ("prolonge le minuteur de 5 minutes", 5),
            ("prolonge d'une heure", 60),
            ("prolonge le minuteur de 2 heures", 120),
            ("repousse le rappel de 10 minutes", 10),
            ("5 minutes de plus", 5),
            ("give me 5 more minutes", 5),
            ("push it back an hour", 60),
            ("add 5 minutes to the timer", 5),
            ("rajoute 5 minutes au minuteur de 10 minutes", 5),
            ("enleve 2 minutes", -2),
            ("enlève 2 minutes au minuteur", -2),
            ("raccourcis le minuteur de 5 minutes", -5),
            ("réduis-le de 5 minutes", -5),
            ("avance le minuteur de 5 minutes", -5),
            ("mets 5 minutes de moins", -5),
            ("take 5 minutes off", -5),
            ("shorten the timer by 5 minutes", -5),
            ("tu peux rajouter 5 minutes stp", 5),
            ("rajoute 5 minutes s'il te plaît", 5),
            ("rajoute au moins 5 minutes", 5),
            ("prolonge le minuteur des pâtes de 5 minutes", 5),
            ("prolonge le minuteur du four de 5 minutes", 5),
            ("prolonge la cuisson de 5 minutes", 5),
            ("rajoute 5 minutes au minuteur des lasagnes", 5),
            ("repousse le rappel du dentiste d'une heure", 60),
            ("décale le rappel 10 minutes plus tard", 10),
            ("décale le rappel 10 minutes plus tôt", -10),
            ("enlève 5 minutes de plus", -5),
            ("enlève encore 5 minutes supplémentaires", -5),
            ("remove another 5 minutes", -5),
            ("shorten it by 5 more minutes", -5),
            ("réduit le minuteur de 5 minutes", -5),
            ("-5 minutes", -5),
            ("laisse-moi 5 minutes de plus", 5),
            ("reporte le rappel d'une heure", 60),
            ("repousse-le de 2 heures", 120),
            ("tu peux le prolonger de 5 minutes", 5),
            ("rajoute 5 minutes pour les pâtes", 5),
            ("rajoute 5 minutes à celui de 10 minutes", 5),
            ("j'ai besoin de 5 minutes de plus", 5),
            ("il me faut 5 minutes de plus", 5),
            ("est-ce que tu peux rajouter 5 minutes", 5),
            ("prolonge le minuteur des pâtes de 2 heures", 120),
            ("enlève une minute", -1),
            ("moins 5 minutes", -5),
        ] {
            assert_eq!(shift(text), Some(by(minutes)), "{text}");
            let written = by(minutes).to_string();
            assert_eq!(shift(&written), Some(by(minutes)), "{written}");
        }
    }

    #[test]
    fn a_shift_that_may_be_something_else_is_none() {
        for text in [
            "rajoute 5",
            "rajoute 5 minutes et enlève 2 minutes",
            "prolonge le minuteur",
            "prolonge le minuteur de 5 à 10 minutes",
            "décale-le de 5 minutes, à 18 h",
            "décale le rappel de 8h à 9h",
            "repousse le rappel, 9h30",
            "décale-le, 9h",
            "repousse le rappel de 9h",
            "décale le rappel pour une réunion de 30 minutes",
            "double le minuteur de 10 minutes",
            "repousse le rappel du dentiste de 9h",
            "réduis-le à 5 minutes",
            "20 minutes",
            "prolonge le rappel de 9h",
            "enlève celui de 10 minutes",
            "supprime le rappel de 10 minutes",
            "enlève le 10 minutes",
            "coupe le minuteur de 10 minutes",
            "remove the 5 minute timer",
            "prolonge celui de 10 minutes",
            "prolonge le 10 minutes",
            "on a rajouté 5 minutes",
            "c'est rajouté, 5 minutes",
            "ma montre retarde de 5 minutes",
            "le four rajoute 5 minutes",
            "c'est 5 minutes de moins",
            "est-ce que 5 minutes de plus suffit",
            "retard de 5 minutes",
            "rajoute 5 minutes non",
            "avance-le de 5 minutes plus tard",
            "rajoute 5 minutes à chaque minuteur",
            "add another 5 minute timer",
            "add a 10 minute reminder",
            "ajoute les pâtes 10 minutes",
            "rajoute 5 minutes de moins",
            "take 5 more minutes",
            "décale de 10 minutes en avant",
            "décale le rappel d'une heure en avance",
            "finalement pas 5 minutes de plus",
            "arrête de rajouter 5 minutes",
            "ne rajoute pas 5 minutes",
            "don't add 5 minutes",
            "no need for 5 more minutes",
            "tu as rajouté 5 minutes de trop",
            "j'ai rajouté 5 minutes",
            "il a rajouté 5 minutes",
            "pourquoi tu rajoutes 5 minutes",
            "si je rajoute 5 minutes ça sonne à quelle heure",
            "repousse le rappel à demain, 1 heure plus tard",
            "repousse le rappel à midi, une heure plus tard",
            "ajoute 10 minutes de marche au texte du rappel",
            "ajoute 10 minutes au texte du rappel",
            "rajoute 5 minutes aux pâtes et mets le riz à 10 minutes",
            "rajoute 5 minutes aux pâtes et décale le dentiste à demain",
        ] {
            assert_eq!(shift(text), None, "{text}");
        }
    }

    #[test]
    fn a_whole_length_is_certain_or_none() {
        for (text, minutes) in [
            ("réduis-le à 5 minutes", 5),
            ("mets plutôt une vingtaine de minutes", 20),
            ("passe de 10 à 20 minutes", 20),
            ("en fait 20 minutes stp", 20),
            ("mets le minuteur des pâtes à 20 minutes", 20),
            ("réduit le minuteur du four à 5 minutes", 5),
            ("dans un quart d'heure", 15),
        ] {
            assert_eq!(whole_length(text), Some(by(minutes).length), "{text}");
        }
        for text in [
            "encore 5 minutes",
            "c'est 5 minutes de trop",
            "arrête le minuteur dans 5 minutes",
            "pause 5 minutes",
            "mets-le à 9h30",
            "mets-le à 18 h",
            "rajoute 5 minutes",
            "quelques minutes",
            "5 à 10 minutes",
            "à 18h pour une réunion de 30 minutes",
            "la réunion de 30 minutes est demain",
            "le minuteur de 10 minutes c'est pour les pâtes",
            "change le minuteur de 10 minutes",
            "renomme le minuteur de 10 minutes en pâtes",
            "mets le rappel 10 minutes avant",
            "repousse le rappel à 5 minutes avant midi",
            "rajoute 5 minutes aux pâtes et mets le riz à 10 minutes",
            "-5 minutes",
        ] {
            assert_eq!(whole_length(text), None, "{text}");
        }
    }

    #[test]
    fn a_length_is_written_in_words() {
        assert_eq!(in_words(Duration::from_mins(90)), "90 minutes");
        assert_eq!(in_words(Duration::from_secs(90)), "90 secondes");
    }
}
