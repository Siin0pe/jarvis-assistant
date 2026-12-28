//! English words the change rule of a running timer reads.

/// How Jarvis says that nothing is left to change.
pub(super) const NONE_RUNS: &[&str] = &["no timer", "no running"];

/// Words that refuse a direction: « don't ».
pub(super) const REFUSED: &[&str] = &["not ", "n't "];

/// Stems of verbs that take time off.
pub(super) const LESS: &[&str] = &["retir", "shorten"];

/// Stems of verbs that add time.
pub(super) const MORE: &[&str] = &["extend", "add "];

/// Words that give an hour or a day instead of a length.
pub(super) const UNTIL: &[&str] = &[" to ", "until", "tomorrow"];

/// The minute word.
pub(super) const MINUTE: &[&str] = &["minute"];

/// The hour word.
pub(super) const HOUR: &[&str] = &["hour"];

/// Words of a reminder that is no timer.
pub(super) const REMINDERS: &[&str] = &["reminder", "alarm"];

/// Stems of verbs that move a time.
pub(super) const MOVE: &[&str] = &[];

/// Units an answer may give.
pub(super) const UNITS: &[&str] = &["minute", "hour", "second"];

/// Units that make an answer unclear.
pub(super) const UNIT_SHORT: &[&str] = &["minute", "second"];

/// Stems of verbs that take time off in a question.
pub(super) const TAKES_OFF: &[&str] = &["shorten"];

/// Words of a question that asks how much is taken off.
pub(super) const BY: &[&str] = &[];

/// Words of a question that asks for the whole new length.
pub(super) const WHOLE_ASKS: &[&str] = &[];

/// Words of a question that ask an hour of the clock.
pub(super) const TIME_WORDS: &[&str] = &["what time", "when"];

/// Words that give up on a request, or make it one for a moment of the day.
pub(super) const NO_LENGTH: &[&str] = &[
    "stop",
    "cancel",
    "never mind",
    "noon",
    "midnight",
    "tomorrow",
    "remind",
];

/// Words that ask for a new timer.
pub(super) const NEW_ONE: &[&str] = &["a timer"];

/// How Jarvis offers a new timer when none runs.
pub(super) const OFFERS: &[&str] = &[" one?", "a new"];

/// What refuses the offer of a new timer.
pub(super) const NO_OFFER: &[&str] = &[];

/// Answers of thanks, which close the exchange.
pub(super) const OVER: &[&str] = &["thanks", "no thanks"];

/// Endings that say the length is about the one given just before.
pub(super) const MEANT_SUFFIXES: &[&str] = &[];

/// Whole phrases that say the length is about the one given just before.
pub(super) const MEANT_EXACT: &[&str] = &[];

/// English has no words before a unit answer.
pub(super) const UNIT_PREFIXES: &[&str] = &[];
