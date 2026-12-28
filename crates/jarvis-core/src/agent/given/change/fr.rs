//! French words the change rule of a running timer reads.

/// How Jarvis says that nothing is left to change.
pub(super) const NONE_RUNS: &[&str] = &[
    "aucun minut",
    "aucune minut",
    "pas de timer",
    "plus actif",
    "rien en cours",
    "ne trouve",
    "nouveau ?",
    "aucun rappel",
    "aucun timer",
    "aucun ne",
    "aucun en",
    "pas de minut",
    "plus de minut",
    "rien à",
    "n'y en a",
    "est terminé",
    "déjà terminé",
    "est fini",
    "déjà fini",
    "a sonné",
    "déjà sonné",
    "relanc",
];

/// Words that refuse a direction: « ne prolonge pas ».
pub(super) const REFUSED: &[&str] = &[" pas"];

/// Stems of verbs that take time off.
pub(super) const LESS: &[&str] = &["raccourc", "enlèv", "enlev", "rédui", "retir"];

/// Stems of verbs that add time.
pub(super) const MORE: &[&str] = &["prolong", "rallong", "rajout", "ajout"];

/// Words that give an hour or a day instead of a length.
pub(super) const UNTIL: &[&str] = &["à ", "jusqu", "demain", "ce soir"];

/// The minute word.
pub(super) const MINUTE: &[&str] = &["minute"];

/// The hour word.
pub(super) const HOUR: &[&str] = &["heure"];

/// Words of a reminder that is no timer.
pub(super) const REMINDERS: &[&str] = &["rappel", "réveil"];

/// Stems of verbs that move a time.
pub(super) const MOVE: &[&str] = &[
    "décal", "decal", "repouss", "déplac", "avanc", "report", "recul",
];

/// Units an answer may give.
pub(super) const UNITS: &[&str] = &["minute", "heure", "second"];

/// Units that make an answer unclear.
pub(super) const UNIT_SHORT: &[&str] = &["minute", "second"];

/// Stems of verbs that take time off in a question.
pub(super) const TAKES_OFF: &[&str] = &["rédui", "retir", "enlev", "enlèv", "raccourc", "en moins"];

/// Words of a question that asks how much is taken off.
pub(super) const BY: &[&str] = &["de combien"];

/// Words of a question that asks for the whole new length.
pub(super) const WHOLE_ASKS: &[&str] = &["à combien", "doit-il durer"];

/// Words of a question that ask an hour of the clock.
pub(super) const TIME_WORDS: &[&str] = &["quelle heure", "quand"];

/// Words that give up on a request, or make it one for a moment of the day.
pub(super) const NO_LENGTH: &[&str] = &[
    "laisse",
    "oublie",
    "annul",
    "tant pis",
    "rien",
    "stop",
    "midi",
    "minuit",
    "demain",
    "soir",
    "matin",
    "rappel",
    "préviens",
];

/// Words that ask for a new timer.
pub(super) const NEW_ONE: &[&str] = &[
    "un minuteur",
    "une minuterie",
    "un timer",
    "un nouveau",
    "un autre",
];

/// How Jarvis offers a new timer when none runs.
pub(super) const OFFERS: &[&str] = &[
    " un ?",
    " une ?",
    "nouveau",
    "nouvelle",
    "un autre",
    "relanc",
    "lancer un",
    "créer un",
    "mettre un",
];

/// What refuses the offer of a new timer.
pub(super) const NO_OFFER: &[&str] = &["non"];

/// Answers of thanks, which close the exchange.
pub(super) const OVER: &[&str] = &["merci", "non merci"];

/// Endings that say the length is about the one given just before.
pub(super) const MEANT_SUFFIXES: &[&str] = &["-les", " les"];

/// Whole phrases that say the length is about the one given just before.
pub(super) const MEANT_EXACT: &[&str] = &["de plus", "en plus", "de moins", "en moins"];

/// Words a unit answer may start with before the unit itself.
pub(super) const UNIT_PREFIXES: &[&str] = &["en ", "des "];
