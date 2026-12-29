//! The English words of a length of time.

use text2num::Language;

pub(super) const NUMBER_LANGUAGES: &[fn() -> Language] = &[Language::english];

pub(super) const FROM_NOW: &[&str] = &["in", "within"];

#[rustfmt::skip]
pub(super) const DAY_PARTS: &[&str] = &[
    "the", "my", "your", "his", "her", "our", "their", "this", "that",
];

pub(super) const LEADS: &[&str] = &["of", "to", "about"];

pub(super) const PURPOSE: &[&str] = &["for"];

pub(super) const CLOCK: &[&str] = &["at", "by"];

#[rustfmt::skip]
pub(super) const NOW_TAILS: &[&[&str]] = &[
    &["from", "now"], &["starting", "now"], &["right", "now"], &["now"], &["later"],
];

pub(super) const TIMERS: &[&str] = &["timer", "countdown"];

pub(super) const BEFORE_TIMER: &[&str] = &["a", "the", "my", "new", "set", "start"];

#[rustfmt::skip]
pub(super) const FROM_AN_EVENT: &[&str] = &[
    "advance", "early", "before", "after", "prior", "past", "to", "until",
];

#[rustfmt::skip]
pub(super) const ALTERING: &[&str] = &[
    "between", "point", "or", "and", "to", "minus", "less", "more", "until", "before", "after",
    "prior", "past", "since", "ago", "every", "each", "per", "then", "not", "advance", "early",
    "late", "morning", "afternoon", "noon", "evening", "night", "midnight", "tonight", "am", "pm",
    "clock", "end",
];

pub(super) const VAGUE: &[&str] = &["few", "several", "handful", "bunch", "some"];

pub(super) const MOMENTS: &[&str] = &[];

pub(super) const RANGES: &[&str] = &["or", "to"];

#[rustfmt::skip]
pub(super) const HEDGES: &[&str] = &[
    "oh", "or", "no", "sorry", "say", "maybe", "perhaps", "wait", "mean", "i",
];

pub(super) const CORRECTING: &[&str] = &["no"];

pub(super) const AFTER_NUMBER: &[&str] = &["please", "thanks", "plz", "pls"];

pub(super) const AFTER_PART: &[&str] = &["exactly", "for", "before", "now", "from", "later"];

pub(super) const FRACTIONS: &[&str] = &["half", "quarter", "quarters"];

pub(super) const MULTIPLES: &[&str] = &["third", "twice"];

pub(super) const TIMES: &[&str] = &["times", "x"];

pub(super) const BOUNDS: &[&str] = &["less", "more"];

pub(super) const AND: &[&str] = &["and"];

pub(super) const OR: &[&str] = &["or"];

pub(super) const REACHES: &[&str] = &["to"];

pub(super) const ONE_ARTICLES: &[&str] = &["a", "an"];

pub(super) const NEGATIONS: &[&str] = &["no"];

pub(super) const OF_LINKS: &[&str] = &["of"];

pub(super) const BEFORE_WORDS: &[&str] = &["before"];

pub(super) const PLURAL_UNITS: &[&str] = &[];

pub(super) const HOURS_NAMES: &[&str] = &["h", "hr", "hrs", "hour", "hours"];

pub(super) const MINUTES_NAMES: &[&str] = &["m", "min", "mins", "minute", "minutes"];

pub(super) const SECONDS_NAMES: &[&str] = &["s", "sec", "secs", "second", "seconds"];

pub(super) const COLLECTIVES: &[(&str, u64)] = &[("couple", 2), ("dozen", 12)];

#[rustfmt::skip]
pub(super) const NUMBERS: &[&str] = &[
    "three", "four", "five", "seven", "eight", "nine", "eleven", "twelve", "thirteen", "fourteen",
    "fifteen", "sixteen", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty",
    "ninety",
];

#[rustfmt::skip]
pub(super) const FOLLOWED: &[&str] = &[
    "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
];

pub(super) const NAMES: &[&str] = &[];

pub(super) const BEFORE_NAMES: &[&str] = &["the", "my"];

pub(super) const OTHERS: &[&str] = &["one", "two", "ten", "hundred"];

pub(super) const MISTAKES: &[(&str, &str)] = &[];

#[rustfmt::skip]
pub(super) const NEUTRAL: &[&str] = &[
    "sorry", "wait", "make", "it", "actually", "instead", "almost", "a", "an", "the", "another",
    "other", "yes", "say", "just", "only", "again", "once", "approximately", "around", "exactly",
    "alarm", "reminder", "duration", "time", "set", "start", "me", "my", "new", "give", "i", "want",
    "need", "bro", "mate", "tea", "coffee", "eggs", "pasta", "rice", "pizza", "oven", "simple",
    "direct",
];

pub(super) const INTRODUCING: &[&str] = &["in", "at", "on", "with", "of", "before", "when", "the"];

pub(super) const DATE_ARTICLES: &[&str] = &[];

pub(super) const ACTION_LINKS: &[&str] = &[];

pub(super) const NAMING_A_LENGTH: &[&str] = &[];

pub(super) const PER: &[&str] = &["per"];

pub(super) const SUBTRACTING: &[&str] = &["minus"];

pub(super) const ONE_AND_A_HALF: &[&[&str]] = &[&["and", "a", "half"]];

pub(super) const QUARTER: &[&str] = &["quarter"];

pub(super) const QUARTERS: &[&str] = &["quarters"];

pub(super) const HALVES: &[&str] = &["half"];

pub(super) const OF_ONE: &[&str] = &["an", "a"];

pub(super) const TO_UNIT: &[&str] = &["an", "a", "of"];

pub(super) const SOON: &[&str] = &[];

pub(super) const OF_BOUND: &[&str] = &["than"];

pub(super) const PART_LINKS: &[&str] = &["of"];

pub(super) const REPEATED: &[&[&str]] = &[&["every"], &["each"]];

pub(super) const RANGE_OPENERS: &[&str] = &["between"];

pub(super) const ONE_HOUR: &[&str] = &["an"];

pub(super) const OF_TIME: &[&str] = &["time", "minutes", "minute", "more", "less"];

pub(super) const ARTICLES: &[&str] = &["a", "some"];

pub(super) const NAME_LEADS: &[&str] = &["the", "my", "reminder"];

pub(super) const NO_ANSWER: &[&str] = &["no", "but", "rather", "actually", "not", "and", "cancel"];

#[rustfmt::skip]
pub(super) const YES_OR_NONE: &[&str] = &[
    "yes", "ok", "stop", "thanks", "nothing", "none", "all", "wait", "what",
];

pub(super) const CORRECTIONS: &[&str] = &["no", "make", "actually", "instead", "rather"];

pub(super) const BESIDE_A_NUMBER: &[&str] = &["it", "please"];

#[rustfmt::skip]
pub(super) const BESIDE_A_LENGTH: &[&str] = &[
    "ok", "a", "an", "and", "half", "quarter", "by", "about", "yes", "for",
];

pub(super) const ONE: &[&str] = &["a"];

pub(super) const MORE_TIME_FIRST: &[(&[&str], bool)] = &[];

pub(super) const HOUR_SIGNS: &[&str] = &["h", "hr", "hrs"];

pub(super) const BEFORE_AN_AMOUNT: &[&str] = &["the"];

#[rustfmt::skip]
pub(super) const MORE_TAILS: &[&[&str]] = &[
    &["more"], &["extra"], &["additional"], &["later"], &["longer"],
];

pub(super) const LESS_TAILS: &[&[&str]] = &[&["earlier"], &["shorter"], &["less"], &["off"]];

pub(super) const HEADS: &[&str] = &["another", "extra", "additional"];

pub(super) const MORE_TIME: &[&[&str]] = &[&["more"], &["less", "time"]];

#[rustfmt::skip]
pub(super) const RINGING: &[&[&str]] = &[
    &["that", "rings"], &["which", "rings"], &["1", "ringing"], &["1", "in"],
];

#[rustfmt::skip]
pub(super) const BETWEEN: &[&str] = &[
    "again", "me", "it", "a", "an", "just", "about", "back", "my", "reminder",
];

pub(super) const UNTIL: &[&[&str]] = &[];

pub(super) const OFF: &[&str] = &["off"];

pub(super) const LESS: &[&str] = &[];

pub(super) const NO_HEAD_AFTER: &[&str] = &[];

#[rustfmt::skip]
pub(super) const BESIDE: &[&str] = &[
    "again", "it", "them", "about", "back", "the", "this", "to", "of", "by", "on", "t", "please",
    "can", "could", "you", "no", "hey", "from",
];

pub(super) const JOINING: &[&str] = &["to", "or", "and"];

pub(super) const LEADING: &[&str] = &["the"];

pub(super) const TELLING: &[&str] = &["a", "another", "other"];

pub(super) const NAMING: &[&str] = &["for", "of", "to"];

#[rustfmt::skip]
pub(super) const NO_NAMES: &[&str] = &[
    "tomorrow", "today", "tonight", "monday", "tuesday", "wednesday", "thursday", "friday",
    "saturday", "sunday", "week", "month", "day", "noon", "midnight", "morning", "evening", "night",
    "text", "name", "title", "note", "message", "list", "more", "less", "each", "all", "every",
    "both",
];

pub(super) const EITHER_WAY: &[&str] = &["push", "bump"];

#[rustfmt::skip]
pub(super) const DIRECT: &[&str] = &[
    "me", "again", "just", "about", "off", "please", "to", "another",
];

#[rustfmt::skip]
pub(super) const NOT_WHOLE: &[&str] = &[
    "again", "before", "after", "and", "if", "not", "stop", "pause",
];

pub(super) const STANDING_FOR: &[&str] = &[];

pub(super) const OF_NAMED: &[&str] = &[];

pub(super) const REMINDERS: &[&str] = &["reminder", "alarm"];

pub(super) const WAKE_UPS: &[&str] = &[];

pub(super) const DONE_ENDINGS: &[&str] = &[];

pub(super) const SUBJECTS: &[&str] = &["the", "my"];

pub(super) const TOWARDS: &[&str] = &["to"];

pub(super) const LATE: &[&str] = &[];

pub(super) const DOUBLING: &[&str] = &[];

pub(super) const EITHER_TAKING: &[&str] = &["take"];

pub(super) const EITHER_TAKING_STARTS: &[&str] = &[];

pub(super) const AMOUNT_LINKS: &[&str] = &["by", "back"];

pub(super) const OF: &[&str] = &[];

pub(super) const OF_ARTICLES: &[&str] = &[];

pub(super) const BOUND: &[(&str, &[&str], &[&str])] = &[];

pub(super) const AFTER_THE_LENGTH: &[&str] = &["for"];

pub(super) const DEFINITE_ARTICLES: &[&str] = &["the"];

pub(super) const LINKS: &[&str] = &["into", "with"];

pub(super) const UNIT_LINKS: &[&str] = &["for"];

pub(super) const ENDS: &[&str] = &["to"];

#[rustfmt::skip]
pub(super) const CHANGING: &[&str] = &[
    "pass", "transform", "chang", "switch", "replac", "reduc", "increas", "decreas", "shorten",
];

pub(super) const SHORTENING: &[&str] = &["reduc", "decreas", "shorten"];

pub(super) const FROM: &[&str] = &["from"];

pub(super) const TAKEN_BACK: &[&[&str]] = &[&["not"], &["instead", "of"], &["rather", "than"]];

pub(super) const YOU: &[&str] = &["you"];

pub(super) const TOLD: &[&str] = &["why", "is", "was"];

pub(super) const BEFORE_THE_OLD: &[&str] = &["the"];

pub(super) const DEFINITE_OR_MINE: &[&str] = &["the", "my"];

pub(super) const ADDING: &[&str] = &["adding"];

pub(super) const REMOVING: &[&str] = &["remov"];

#[rustfmt::skip]
pub(super) const RESIZING: &[&str] = &[
    "extend", "increas", "lengthen", "shorten", "reduc", "postpon", "decreas", "subtract",
];

#[rustfmt::skip]
pub(super) const RESIZERS: &[&str] = &[
    "add", "delay", "longer", "shorter", "cut", "drop", "bump", "lower", "push", "take",
];

pub(super) const REACHING: &[&str] = &["to", "in", "into"];

pub(super) const SETTING: &[&str] = &["set", "make", "change", "reset", "put"];

pub(super) const TYING: &[&str] = &["of", "by"];

pub(super) const EXISTING: &[&str] = &["to", "on", "the", "my"];

#[rustfmt::skip]
pub(super) const TAKING_OFF: &[&str] = &[
    "shorten", "reduc", "decreas", "subtract", "shorter", "cut", "drop", "lower", "take",
];

pub(super) const LENGTHENING: &[&str] = &[];

pub(super) const ADD: &[&str] = &["add"];

pub(super) const CANCELLED_ARTICLES: &[&str] = &["the", "my"];

pub(super) const HAVING: &[&str] = &["have", "ve"];

pub(super) const CANCELLING: &[&str] = &["cut", "drop"];

pub(super) const PHRASES: &[(&str, &str)] = &[(" or so", "")];

pub(super) const FRACTION_SIGNS: &[(&str, &str)] = &[];

pub(super) const SETTINGS: &[&str] = &["degrees", "watts"];

#[rustfmt::skip]
pub(super) const FEELINGS: &[&str] = &[
    "next", "long", "little", "good", "short", "quick", "full", "whole",
];

pub(super) const WHOLLY: &[&str] = &[];

pub(super) const ABOUT_ENDINGS: &[&str] = &[];

pub(super) const A_BEFORE_ABOUT: &[&str] = &[];

pub(super) const ORDINAL_ENDINGS: &[&str] = &["nd", "st", "rd", "th"];

pub(super) const ABOUT_LINKS: &[&str] = &[];

pub(super) const AT: &[&str] = &["at"];

pub(super) const REACHED_AFTER: &[&str] = &[];

pub(super) const ARTICLES_OF_SECOND: &[&str] = &["a", "the"];

pub(super) const ONE_MINUTES: &[&str] = &[];

pub(super) const AFTER_FOUR: &[&str] = &["and", "or", "to", "five", "hundred"];

/// "Second", the ordinal too, and the sign of its unit.
pub(super) const SECOND: (&str, &str) = ("second", "sec");

/// The French oven, which `text2num` reads as an English number.
pub(super) const OVEN: (&str, &str) = ("four", "oven");

pub(super) const BEFORE_ONE: &[&str] = &["of"];
