//! The French words of the day and time a user says.

use icu_locale_core::{Locale, locale};
use text2num::Language;

use super::span::Span;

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

pub(super) const WEEKDAY_LEADS: &[&str] = &["ce", "le", "pour"];

/// Words that change nothing before a day, those of « le 3 » included. The
/// words from here on are folded.
pub(super) const BEFORE_A_DAY: &[&str] = &["pour", "a", "au", "le", "ce"];

pub(super) const THE: &[&str] = &["le", "au"];

pub(super) const AFTER_A_DAY: &[&str] = &["matin", "midi", "soir", "matinee", "stp", "svp"];

pub(super) const PARTS_OF_A_DAY: &[&[&str]] = &[&["apres", "midi"]];

pub(super) const YESTERDAY: &[&str] = &["hier"];

pub(super) const A_DAY_LATER: &[&[&str]] = &[&["apres"]];

pub(super) const A_DAY_EARLIER: &[&[&str]] = &[&["avant"]];

pub(super) const FROM_TODAY: &[&str] = &["dans"];

#[rustfmt::skip]
pub(super) const SPANS: &[(&str, Span)] = &[
    ("jour", Span::Days), ("jours", Span::Days), ("semaine", Span::Weeks),
    ("semaines", Span::Weeks), ("mois", Span::Months), ("an", Span::Years), ("ans", Span::Years),
    ("annee", Span::Years), ("annees", Span::Years),
];

pub(super) const ONE: &[&str] = &["un", "une"];

pub(super) const OF_A_MONTH: &[&str] = &[];

/// Short for the month, and the number 7: « le 20 sept » is no « 20 7 ».
pub(super) const SEPT: (&str, &str) = ("sept", "septembre");

/// `text2num` leaves this number alone where it may mean « new ».
pub(super) const NINE: &str = "neuf";

/// Short names people write that CLDR does not give: « fév ».
pub(super) const TYPED_MONTHS: &[(&str, i8)] = &[("fev", 2)];

pub(super) const LOCALES: &[Locale] = &[locale!("fr")];

pub(super) const NUMBERS: &[fn() -> Language] = &[Language::french];

pub(super) const HOUR_GOES_ON: &[&str] = &["h", "heure", "heures", "demie", "demi", "quart", "et"];

#[rustfmt::skip]
pub(super) const HOUR_LEADS_ON: &[&str] = &[
    "a", "vers", "pour", "moins", "du", "de", "l", "le", "et",
];

#[rustfmt::skip]
pub(super) const HOUR_REST: &[&str] = &[
    "zero", "trente", "quarante", "cinquante", "midi", "minuit", "matin", "soir", "pile",
    "precises", "stp",
];

#[rustfmt::skip]
pub(super) const REMINDS: &[[&str; 2]] = &[
    ["rappelle", "moi"], ["rappele", "moi"], ["rapelle", "moi"], ["rappel", "moi"],
    ["me", "rappeler"],
];

pub(super) const PARTS_OF_AN_HOUR: &[&str] = &["demi", "demie", "quart", "moins"];

pub(super) const AT: &[&str] = &["a", "vers"];

pub(super) const NOON: &[&str] = &["midi"];

pub(super) const HOURS: &[&str] = &["h", "heure", "heures"];
