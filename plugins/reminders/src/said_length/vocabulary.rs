//! The words around a length of time, and what each one says of it.

use super::unit::Unit;

/// Words that say a length counts from now, before it: « dans », « d'ici ».
pub(crate) const FROM_NOW: &[&str] = &[
    "dans", "dan", "ds", "in", "ici", "within", "pendant", "sous",
];

/// What follows « dans » or « in » when it says a part of the day.
pub(crate) const DAY_PARTS: &[&str] = &[
    "la", "le", "les", "l", "the", "mon", "ma", "mes", "ton", "ta", "tes", "son", "sa", "ses",
    "notre", "nos", "votre", "vos", "leur", "leurs", "ce", "cet", "cette", "ces", "my", "your",
    "his", "her", "our", "their", "this", "that",
];

/// Words that make hours a length for a timer: « un minuteur de deux heures ».
pub(super) const LEADS: &[&str] = &["d", "de", "of", "sur", "to", "encore", "environ", "about"];

/// Words before a length or an hour of the clock, that do not tell which.
/// After the length, they say what it is for.
pub(super) const PURPOSE: &[&str] = &["pour", "for"];

/// Words that announce an hour of the clock, and a length only when what
/// follows is not hours: « un minuteur à dix minutes ».
pub(super) const CLOCK: &[&str] = &["à", "at", "vers", "by"];

/// What may follow a length and says it counts from now.
pub(super) const NOW_TAILS: &[&[&str]] = &[
    &["à", "partir", "de", "maintenant"],
    &["à", "compter", "de", "maintenant"],
    &["dès", "maintenant"],
    &["maintenant"],
    &["from", "now"],
    &["starting", "now"],
    &["right", "now"],
    &["tout", "de", "suite"],
    &["now"],
    &["plus", "tard"],
    &["later"],
];

/// The names of a timer.
pub(crate) const TIMERS: &[&str] = &[
    "minuteur",
    "minuterie",
    "chrono",
    "chronomètre",
    "timer",
    "countdown",
    "rebours",
];

/// Words that may stand before the name of a timer: « acheter un minuteur » is
/// no timer.
pub(super) const BEFORE_TIMER: &[&str] = &[
    "1", "un", "une", "le", "la", "mon", "ma", "nouveau", "a", "the", "my", "new", "mets", "met",
    "moi", "lance", "démarre", "set", "start",
];

/// Words that count a length from an event the model knows: « dix minutes
/// avant midi ».
pub(super) const FROM_AN_EVENT: &[&str] = &[
    "avance", "advance", "early", "avant", "après", "apres", "before", "after", "prior", "past",
    "to", "jusqu", "jusque", "until",
];

/// Words that change the length beside them, or make it another thing: a
/// length with one of them is not understood.
pub(super) const ALTERING: &[&str] = &[
    "entre",
    "between",
    "virgule",
    "point",
    "ou",
    "or",
    "et",
    "and",
    "to",
    "plus",
    "moins",
    "minus",
    "less",
    "more",
    "avant",
    "après",
    "apres",
    "jusqu",
    "jusque",
    "until",
    "before",
    "after",
    "prior",
    "past",
    "depuis",
    "since",
    "ago",
    "chaque",
    "every",
    "each",
    "tous",
    "toutes",
    "per",
    "sauf",
    "puis",
    "then",
    "pas",
    "non",
    "not",
    "avance",
    "advance",
    "early",
    "retard",
    "late",
    "tôt",
    "matin",
    "matinée",
    "midi",
    "soir",
    "soirée",
    "minuit",
    "nuit",
    "morning",
    "afternoon",
    "noon",
    "evening",
    "night",
    "midnight",
    "tonight",
    "am",
    "pm",
    "clock",
    "fin",
    "début",
    "end",
];

/// Words of an amount that nobody can count.
pub(super) const VAGUE: &[&str] = &[
    "quelque",
    "quelques",
    "plusieurs",
    "poignée",
    "few",
    "several",
    "handful",
    "bunch",
    "some",
];

/// Lengths that nobody can count, after « dans ».
pub(super) const MOMENTS: &[&str] = &[
    "instant",
    "peu",
    "longtemps",
    "instants",
    "moment",
    "moments",
];

/// Words between the two numbers of a range: « 5 à 10 minutes ».
pub(super) const RANGES: &[&str] = &["à", "a", "ou", "or", "to"];

/// Words before a second number that makes a range with the first: « dix,
/// voire quinze minutes ».
pub(super) const HEDGES: &[&str] = &[
    "en",
    "fait",
    "ah",
    "oh",
    "oups",
    "mince",
    "mets",
    "ou",
    "or",
    "euh",
    "allez",
    "enfin",
    "non",
    "no",
    "pardon",
    "sorry",
    "say",
    "voir",
    "voire",
    "disons",
    "mettons",
    "peut",
    "être",
    "etre",
    "même",
    "plutôt",
    "plutot",
    "maybe",
    "perhaps",
    "finalement",
    "attends",
    "wait",
    "je",
    "veux",
    "dire",
    "dirais",
    "mean",
    "i",
    "dis",
    "crois",
];

/// Words that take back a length for the number after them, wherever it is.
pub(super) const CORRECTING: &[&str] = &["non", "no", "fait", "oups", "plutôt", "plutot", "enfin"];

/// Words that may follow a number alone: « dix, s'il te plaît ».
pub(super) const AFTER_NUMBER: &[&str] = &[
    "s",
    "il",
    "te",
    "vous",
    "plaît",
    "plait",
    "stp",
    "svp",
    "please",
    "merci",
    "thanks",
    "jarvis",
    "environ",
    "silteplait",
    "silteplaît",
    "sil",
    "plz",
    "pls",
    "bcp",
    "beaucoup",
    "steuplait",
    "steuplaît",
    "stpp",
];

/// Words that may follow the unsaid unit of « une heure trente », with those of
/// [`AFTER_NUMBER`]: another one is what is counted, « 2 heures, 12 invités ».
pub(super) const AFTER_PART: &[&str] = &[
    "grand",
    "max",
    "maxi",
    "maximum",
    "pile",
    "exactement",
    "exactly",
    "pour",
    "for",
    "avant",
    "before",
    "à",
    "dès",
    "maintenant",
    "now",
    "from",
    "tout",
    "plus",
    "later",
    "de",
    "d",
    "et",
    "puis",
];

/// Words of a fraction, which a number may count: « trois quarts ».
pub(super) const FRACTIONS: &[&str] = &[
    "demi", "demie", "half", "quart", "quarts", "quarter", "quarters",
];

/// Words that make a part or several of the length after them: « la moitié
/// d'une heure ».
pub(super) const MULTIPLES: &[&str] = &[
    "moitié", "moitie", "tiers", "double", "triple", "third", "twice",
];

/// Words that count a length several times after a number: « 2 fois dix
/// minutes », and not « encore une fois dans dix minutes ».
pub(super) const TIMES: &[&str] = &["fois", "times", "x"];

/// Words that bound a length: « moins de dix minutes », "more than".
pub(super) const BOUNDS: &[&str] = &["moins", "plus", "less", "more"];

/// Whether `word` is a number in digits, « 1,5 » included.
pub(super) fn is_a_number(word: &str) -> bool {
    word.starts_with(|first: char| first.is_ascii_digit())
}

/// Whether the word at `at` is a unit. A letter alone needs its number: the
/// « s » of « s'il te plaît » is no second.
pub(super) fn is_a_unit(words: &[&str], at: usize) -> bool {
    words.get(at).is_some_and(|word| {
        let counted = || {
            at.checked_sub(1)
                .and_then(|before| words.get(before))
                .is_some_and(|before| is_a_number(before) || VAGUE.contains(before))
        };
        let polite = words.get(at + 1) == Some(&"il");
        Unit::of(word).is_some() && (word.len() > 1 || counted() && !polite)
    })
}
