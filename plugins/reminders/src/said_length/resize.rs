//! The words that make a timer longer or shorter, and those that give its
//! whole length.

use super::neutral::is_neutral;
use super::vocabulary::TIMERS;

/// How a word that adds time starts, whatever its ending.
const ADDING: &[&str] = &["ajout", "rajout", "adding"];

/// How a word that takes time off, or cancels the timer itself, starts.
const REMOVING: &[&str] = &["enlev", "enlèv", "retir", "remov", "supprim"];

/// How another word that makes a timer longer or shorter starts.
const RESIZING: &[&str] = &[
    "prolong", "rallong", "ralong", "allong", "along", "augment", "décal", "decal", "repouss",
    "recul", "avanc", "retard", "réduis", "reduis", "réduit", "reduit", "réduir", "reduir",
    "raccourc", "racourc", "diminu", "baiss", "doubl", "étend", "etend", "écourt", "ecourt",
    "extend", "increas", "lengthen", "shorten", "reduc", "postpon", "reporte", "decreas",
    "subtract",
];

/// Whole words that do so.
const RESIZERS: &[&str] = &[
    "add", "delay", "longer", "shorter", "coupe", "manque", "pousse", "pousser", "monte", "vire",
    "cut", "drop", "bump", "lower", "push", "take", "ôte",
];

/// Words right before a whole new length: « à dix minutes », « dans dix
/// minutes ».
const REACHING: &[&str] = &["à", "to", "dans", "in", "into"];

/// Words that set a timer, and so give its whole length.
pub(super) const SETTING: &[&str] = &[
    "mets", "met", "mettre", "mettez", "remets", "remet", "passe", "passer", "règle", "regle",
    "set", "make", "change", "lance", "relance", "reset", "put",
];

/// Words that tie a length to what comes before it: « prolonge de dix ».
pub(super) const TYING: &[&str] = &["de", "d", "of", "by", "du"];

/// Words between « ajoute » and « minuteur » when the timer is there already.
const EXISTING: &[&str] = &["au", "à", "to", "sur", "on", "le", "the", "mon", "my"];

/// Whether `word` makes a timer longer or shorter.
pub(super) fn is_resizing(word: &str) -> bool {
    RESIZERS.contains(&word)
        || [ADDING, REMOVING, RESIZING]
            .iter()
            .any(|starts| starts.iter().any(|start| word.starts_with(start)))
}

/// Whether `words` make a timer longer or shorter, and not « ajoute un
/// minuteur », which is one more, « enlève le minuteur », which cancels it, or
/// « j'ai rajouté des pâtes », which tells why.
pub(super) fn resizes(words: &[&str]) -> bool {
    words.iter().enumerate().any(|(at, word)| {
        let starts = |starts: &[&str]| starts.iter().any(|start| word.starts_with(start));
        let after = &words[at + 1..];
        let adds = *word == "add" || starts(ADDING);
        let one_more = adds
            && after
                .iter()
                .position(|word| TIMERS.contains(word))
                .is_some_and(|timer| !after[..timer].iter().any(|word| EXISTING.contains(word)));
        let cancels = starts(REMOVING)
            && matches!(after, [article, timer, ..]
                if ["le", "la", "mon", "ce", "the", "my"].contains(article)
                    && TIMERS.contains(timer));
        let told = at > 0 && ["ai", "have", "ve"].contains(&words[at - 1]);
        is_resizing(word) && !one_more && !cancels && !told
    })
}

/// How a word that takes time off, beside those of [`REMOVING`], starts.
const TAKING_OFF: &[&str] = &[
    "réduis", "reduis", "réduit", "reduit", "réduir", "reduir", "raccourc", "racourc", "diminu",
    "baiss", "écourt", "ecourt", "avanc", "shorten", "reduc", "decreas", "subtract", "shorter",
    "coupe", "vire", "cut", "drop", "lower", "take", "ôte",
];

/// Whether `verb`, which makes a timer longer or shorter, takes time off.
pub(super) fn takes_off(verb: &str) -> bool {
    [REMOVING, TAKING_OFF]
        .iter()
        .any(|starts| starts.iter().any(|start| verb.starts_with(start)))
}

/// How a word that changes a length, and no hour, starts.
const LENGTHENING: &[&str] = &["prolong", "rallong", "ralong", "allong"];

/// Whether `verb` may cancel the timer named after it: « coupe le minuteur ».
pub(super) fn cancels(verb: &str) -> bool {
    ["coupe", "vire", "cut", "drop"].contains(&verb)
}

/// Whether `verb` makes a timer longer, and moves nothing to an hour.
pub(super) fn lengthens(verb: &str) -> bool {
    LENGTHENING.iter().any(|start| verb.starts_with(start))
}

/// Whether what follows `verb` is an amount, never an hour of the clock:
/// « rajoute deux heures », and not « décale-le, neuf heures ».
pub(super) fn only_adds_or_removes(verb: &str) -> bool {
    verb == "add"
        || [ADDING, REMOVING]
            .iter()
            .any(|starts| starts.iter().any(|start| verb.starts_with(start)))
}

/// Whether the words before a length make it a whole one: « mets-le à », « en
/// fait mets plutôt ».
pub(super) fn is_whole(before: &[&str]) -> bool {
    // « Ajoute au minuteur cinq minutes », "add to the timer five minutes"
    let mut timer = false;
    for word in before.iter().rev() {
        if SETTING.contains(word) || REACHING.contains(word) && !timer {
            return true;
        }
        if TYING.contains(word) || !is_neutral(word) {
            return false;
        }
        timer |= TIMERS.contains(word);
    }
    false
}
