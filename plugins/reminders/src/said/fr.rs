//! The French words of the day and time a user says.

use jiff::civil::Weekday;

pub(super) const STARTS: &[&str] = &["jusqu", "après", "avant"];

pub(super) const LATER: &[&str] = &["dans", "ici"];

#[rustfmt::skip]
pub(super) const CORRECTIONS: &[&str] = &[
    "ou", "non", "enfin", "plutôt", "plutot", "pardon", "finalement", "euh",
];

#[rustfmt::skip]
pub(super) const TIME_WORDS: &[&str] = &[
    "heure", "heures", "minute", "minutes", "seconde", "secondes", "midi", "minuit",
];

pub(super) const DIGIT_TIME_UNITS: &[&str] = &["h", "min", "mins", "mn", "sec", "secs", "s"];

pub(super) const HOUR_LEADS: &[&str] = &["à", "vers"];

#[rustfmt::skip]
pub(super) const HOUR_WORDS: &[&str] = &[
    "une", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze",
];

pub(super) const CLOCK_PHRASES: &[&[&str]] = &[];

pub(super) const AT_LEADS: &[&str] = &["à"];

pub(super) const NO_HOUR_AFTER_AT: &[&str] = &["peine", "peu"];

pub(super) const PURPOSES: &[&str] = &[" pour "];

pub(super) const DOTTED_MERIDIEMS: &[&str] = &[];

pub(super) const MERIDIEMS: &[&str] = &[];

pub(super) const NAMED_HOURS: &[&str] = &["midi", "minuit"];

pub(super) const BEFORE_AN_HOUR: &[&str] = &["à", "vers"];

pub(super) const COUNTED: &[&str] = &["dans", "ici", "avant", "après"];

#[rustfmt::skip]
pub(super) const FEASTS: &[&str] = &[
    "noël", "noel", "pâques", "paques", "toussaint", "réveillon", "reveillon",
];

pub(super) const HOUR_ANNOUNCERS: &[&str] = &["à", "vers", "pour"];

#[rustfmt::skip]
pub(super) const CLOCK_NUMBERS: &[&str] = &[
    "une", "deux", "trois", "quatre", "cinq", "six", "sept", "huit", "neuf", "dix", "onze", "douze",
    "treize", "quatorze", "quinze", "seize", "vingt", "zéro",
];

pub(super) const PARTS_NAMED_AFTER: &[&str] = &["après-midi", "après midi"];

pub(super) const DATE_LEADS: &[(&str, &[&str])] = &[("le", &["matin", "soir"])];

pub(super) const HOUR_SIGNS: &[&str] = &["h"];

pub(super) const ORDINAL_ENDINGS: &[&str] = &["er"];

#[rustfmt::skip]
pub(super) const WEEKDAYS: &[(&str, Weekday)] = &[
    ("lundi", Weekday::Monday), ("mardi", Weekday::Tuesday), ("mercredi", Weekday::Wednesday),
    ("jeudi", Weekday::Thursday), ("vendredi", Weekday::Friday), ("samedi", Weekday::Saturday),
    ("dimanche", Weekday::Sunday),
];

pub(super) const WEEKDAY_LEADS: &[&str] = &["ce", "le", "pour"];
