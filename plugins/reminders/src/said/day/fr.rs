//! French words that name tomorrow or the day after, typed in haste too.

/// The next day in French, typed in haste too.
pub(super) const NEXT_DAY: &[&str] = &["demain", "lendemain", "demin"];

/// Words that name the day after by themselves.
pub(super) const DAY_AFTER_TOMORROW: &[&str] = &["surlendemain"];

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
    "lendemain", "matin", "matinée", "midi", "après", "apres", "soir", "soirée", "nuit", "minuit",
    "noël", "noel", "prochain", "prochaine",
];

pub(super) const EACH: &[&str] = &["tous", "toutes", "chaque"];

pub(super) const A_YEAR: &[&[&str]] = &[&["un", "an"]];

pub(super) const THIS_DAY: &[(&str, &str)] = &[("ce", "jour")];

pub(super) const TODAY: &[&str] = &["aujourd"];
