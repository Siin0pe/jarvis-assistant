//! French words that name tomorrow or the day after, typed in haste too.

/// Tomorrow in French, typed in haste too.
pub(super) const TOMORROW: &[&str] = &["demain", "demin"];

/// The day after another one, tomorrow when none is said.
pub(super) const NEXT_DAY: &[&str] = &["lendemain"];

/// Words that name the day after by themselves.
pub(super) const DAY_AFTER_TOMORROW: &[&str] = &["surlendemain"];

/// The day before another one, after one of [`BEFORE_IT`]: « mettre en veille »
/// is no day.
const EVE: &str = "veille";

/// « La veille », « l'avant-veille ».
const BEFORE_IT: &[&str] = &["la", "avant"];

/// Whether `word`, folded, after the word `before` it, names a day by another
/// one: « la veille », « le lendemain ».
pub(super) fn is_beside_another(before: &str, word: &str) -> bool {
    word == EVE && BEFORE_IT.contains(&before)
        || NEXT_DAY.contains(&word)
        || DAY_AFTER_TOMORROW.contains(&word)
}

/// Lengths in days, « deux jours avant ».
pub(super) const SPANS: &[&str] = &["jour", "jours", "semaine", "semaines", "mois"];

/// Whether `after`, the folded words after such a length, count it from
/// another day.
pub(super) fn counts_from_another(after: &[&str]) -> bool {
    matches!(
        after,
        ["avant" | "apres", ..] | ["d", "avant" | "apres", ..] | ["plus", "tard" | "tot", ..]
    )
}

/// Whether the two words `before` a next day make it the day after.
pub(super) fn puts_off_a_day(before: [&str; 2]) -> bool {
    matches!(before, [_, "après" | "apres" | "aprés"])
}

#[rustfmt::skip]
pub(super) const DAY_WORDS: &[&str] = &[
    "demain", "aujourd", "jour", "jours", "journée", "journee", "journées", "journees", "semaine",
    "semaines", "mois", "ans", "année", "annee", "années", "annees", "lundi", "lundis", "mardi",
    "mardis", "mercredi", "mercredis", "jeudi", "jeudis", "vendredi", "vendredis", "samedi",
    "samedis", "dimanche", "dimanches", "janvier", "février", "fevrier", "mars", "avril", "mai",
    "juin", "juillet", "août", "aout", "septembre", "octobre", "novembre", "décembre", "decembre",
];

#[rustfmt::skip]
pub(super) const OTHER_TIMES: &[&str] = &[
    "veille", "lendemain", "matin", "matinée", "midi", "après", "apres", "soir", "soirée", "nuit", "minuit",
    "noël", "noel", "prochain", "prochaine",
];

pub(super) const EACH: &[&str] = &["tous", "toutes", "chaque"];

pub(super) const A_YEAR: &[&[&str]] = &[&["un", "an"]];

pub(super) const THIS_DAY: &[(&str, &str)] = &[("ce", "jour")];

pub(super) const TODAY: &[&str] = &["aujourd"];
