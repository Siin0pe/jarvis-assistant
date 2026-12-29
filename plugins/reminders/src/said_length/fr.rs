//! The French words of a length of time.

use text2num::Language;

pub(super) const NUMBER_LANGUAGES: &[fn() -> Language] = &[Language::french];

pub(super) const FROM_NOW: &[&str] = &["dans", "dan", "ds", "ici", "pendant", "sous"];

#[rustfmt::skip]
pub(super) const DAY_PARTS: &[&str] = &[
    "la", "le", "les", "l", "mon", "ma", "mes", "ton", "ta", "tes", "son", "sa", "ses", "notre",
    "nos", "votre", "vos", "leur", "leurs", "ce", "cet", "cette", "ces",
];

pub(super) const LEADS: &[&str] = &["d", "de", "sur", "encore", "environ"];

pub(super) const PURPOSE: &[&str] = &["pour"];

pub(super) const CLOCK: &[&str] = &["à", "vers"];

#[rustfmt::skip]
pub(super) const NOW_TAILS: &[&[&str]] = &[
    &["à", "partir", "de", "maintenant"], &["à", "compter", "de", "maintenant"],
    &["dès", "maintenant"], &["maintenant"], &["tout", "de", "suite"], &["plus", "tard"],
];

pub(super) const TIMERS: &[&str] = &["minuteur", "minuterie", "chrono", "chronomètre", "rebours"];

#[rustfmt::skip]
pub(super) const BEFORE_TIMER: &[&str] = &[
    "1", "un", "une", "le", "la", "mon", "ma", "nouveau", "mets", "met", "moi", "lance", "démarre",
];

pub(super) const FROM_AN_EVENT: &[&str] = &["avance", "avant", "après", "apres", "jusqu", "jusque"];

#[rustfmt::skip]
pub(super) const ALTERING: &[&str] = &[
    "entre", "virgule", "ou", "et", "plus", "moins", "avant", "après", "apres", "jusqu", "jusque",
    "depuis", "chaque", "tous", "toutes", "sauf", "puis", "pas", "non", "avance", "retard", "tôt",
    "matin", "matinée", "midi", "soir", "soirée", "minuit", "nuit", "fin", "début",
];

pub(super) const VAGUE: &[&str] = &["quelque", "quelques", "plusieurs", "poignée"];

#[rustfmt::skip]
pub(super) const MOMENTS: &[&str] = &[
    "instant", "peu", "longtemps", "instants", "moment", "moments",
];

pub(super) const RANGES: &[&str] = &["à", "a", "ou"];

#[rustfmt::skip]
pub(super) const HEDGES: &[&str] = &[
    "en", "fait", "ah", "oups", "mince", "mets", "ou", "euh", "allez", "enfin", "non", "pardon",
    "voir", "voire", "disons", "mettons", "peut", "être", "etre", "même", "plutôt", "plutot",
    "finalement", "attends", "je", "veux", "dire", "dirais", "dis", "crois",
];

pub(super) const CORRECTING: &[&str] = &["non", "fait", "oups", "plutôt", "plutot", "enfin"];

#[rustfmt::skip]
pub(super) const AFTER_NUMBER: &[&str] = &[
    "s", "il", "te", "vous", "plaît", "plait", "stp", "svp", "merci", "jarvis", "environ",
    "silteplait", "silteplaît", "sil", "bcp", "beaucoup", "steuplait", "steuplaît", "stpp",
];

#[rustfmt::skip]
pub(super) const AFTER_PART: &[&str] = &[
    "grand", "max", "maxi", "maximum", "pile", "exactement", "pour", "avant", "à", "dès",
    "maintenant", "tout", "plus", "de", "d", "et", "puis",
];

pub(super) const FRACTIONS: &[&str] = &["demi", "demie", "quart", "quarts"];

pub(super) const MULTIPLES: &[&str] = &["moitié", "moitie", "tiers", "double", "triple"];

pub(super) const TIMES: &[&str] = &["fois"];

pub(super) const BOUNDS: &[&str] = &["moins", "plus"];

pub(super) const AND: &[&str] = &["et"];

pub(super) const OR: &[&str] = &["ou"];

pub(super) const REACHES: &[&str] = &["à"];

pub(super) const ONE_ARTICLES: &[&str] = &["un", "une"];

pub(super) const NEGATIONS: &[&str] = &["non"];

pub(super) const OF_LINKS: &[&str] = &["de", "d"];

pub(super) const BEFORE_WORDS: &[&str] = &["avant"];

pub(super) const PLURAL_UNITS: &[&str] = &["minutes", "heures", "secondes"];

pub(super) const HOURS_NAMES: &[&str] = &["heure", "heures", "heur", "eure", "eures"];

pub(super) const MINUTES_NAMES: &[&str] = &["mn", "mns", "mint", "mints"];

pub(super) const SECONDS_NAMES: &[&str] = &["seconde", "secondes"];

#[rustfmt::skip]
pub(super) const COLLECTIVES: &[(&str, u64)] = &[
    ("dizaine", 10), ("dizaines", 10), ("dizène", 10), ("dizene", 10), ("huitaine", 8),
    ("quinzène", 15), ("quinzene", 15), ("douzaine", 12), ("douzaines", 12), ("quinzaine", 15),
    ("vingtaine", 20), ("trentaine", 30), ("quarantaine", 40), ("cinquantaine", 50),
    ("soixantaine", 60), ("centaine", 100), ("centaines", 100),
];

#[rustfmt::skip]
pub(super) const NUMBERS: &[&str] = &[
    "deux", "trois", "quatre", "cinq", "sept", "huit", "neuf", "onze", "douze", "treize",
    "quatorze", "quinze", "seize", "vingt", "trente", "quarante", "cinquante", "soixante",
];

#[rustfmt::skip]
pub(super) const FOLLOWED: &[&str] = &[
    "dix", "quatre", "vingt", "trente", "quarante", "cinquante", "soixante",
];

pub(super) const NAMES: &[&str] = &["vin", "vins", "tente", "tentes"];

#[rustfmt::skip]
pub(super) const BEFORE_NAMES: &[&str] = &[
    "le", "la", "les", "l", "du", "des", "un", "une", "mon", "ma", "mes", "au",
];

pub(super) const OTHERS: &[&str] = &["un", "une", "dix", "six", "cent", "cents", "vingts"];

#[rustfmt::skip]
pub(super) const MISTAKES: &[(&str, &str)] = &[
    ("diz", "dix"), ("dis", "dix"), ("vin", "vingt"), ("cink", "cinq"), ("cinque", "cinq"),
    ("katre", "quatre"), ("catre", "quatre"), ("karante", "quarante"), ("carante", "quarante"),
];

/// How « vingt et une » goes on after its tens.
pub(super) const AND_ONE: (&str, &str) = ("et", "un");

#[rustfmt::skip]
pub(super) const NEUTRAL: &[&str] = &[
    "plutot", "passe", "change", "remets", "règle", "nan", "mais", "préfère", "prefere", "ai",
    "dit", "pardon", "presque", "ouais", "hop", "oh", "ah", "aimerais", "voudrais", "bien",
    "faudrait", "ça", "ira", "suffira", "marche", "ce", "sera", "serait", "parfait", "mes",
    "spaghettis", "spaghetti", "lentilles", "haricots", "verts", "steak", "poulet", "légumes", "je",
    "j", "on", "va", "dire", "dirais", "plutôt", "un", "une", "1", "le", "la", "les", "l", "autre",
    "nouveau", "nouvelle", "deuxième", "troisième", "euh", "heu", "bah", "ben", "alors", "ok",
    "oui", "hein", "allez", "disons", "mettons", "juste", "seulement", "fois", "approximativement",
    "peu", "près", "grand", "max", "maxi", "maximum", "pile", "exactement", "tout", "beaucoup",
    "alarme", "rappel", "durée", "temps", "compte", "genre", "grosso", "modo", "montre", "en",
    "main", "top", "décompte", "cuisson", "pause", "mets", "met", "moi", "lance", "démarre", "mon",
    "ma", "quoi", "voilà", "voila", "là", "donc", "du", "coup", "fait", "finalement", "même",
    "veux", "faut", "fais", "vas", "y", "dis", "tu", "peux", "pense", "crois", "suffit", "c", "est",
    "tranquille", "mec", "frère", "frérot", "frero", "chef", "poil", "tops", "pomodoro", "sieste",
    "café", "thé", "œuf", "œufs", "oeuf", "oeufs", "pâtes", "pates", "riz", "four", "gâteau",
    "cuisine", "vraiment", "simplement", "vite",
];

#[rustfmt::skip]
pub(super) const INTRODUCING: &[&str] = &[
    "dans", "au", "aux", "à", "sur", "sous", "avec", "de", "du", "d", "avant", "que", "qu", "quand",
    "le", "la", "les", "l",
];

pub(super) const DATE_ARTICLES: &[&str] = &["le"];

pub(super) const ACTION_LINKS: &[&str] = &["de", "d", "que", "qu"];

pub(super) const NAMING_A_LENGTH: &[&str] = &["un", "une", "du", "de", "d"];

pub(super) const PER: &[&str] = &["par"];

pub(super) const SUBTRACTING: &[&str] = &["moins"];

pub(super) const ONE_AND_A_HALF: &[&[&str]] = &[];

pub(super) const QUARTER: &[&str] = &["quart"];

pub(super) const QUARTERS: &[&str] = &["quarts"];

pub(super) const HALVES: &[&str] = &["demi", "demie"];

pub(super) const OF_ONE: &[&str] = &["une"];

pub(super) const TO_UNIT: &[&str] = &["d", "de"];

pub(super) const SOON: &[&str] = &["ici"];

pub(super) const OF_BOUND: &[&str] = &["de", "d"];

pub(super) const PART_LINKS: &[&str] = &["de", "des", "d"];

pub(super) const REPEATED: &[&[&str]] = &[&["toutes", "les"], &["tous", "les"]];

pub(super) const RANGE_OPENERS: &[&str] = &["entre"];

pub(super) const ONE_HOUR: &[&str] = &["un", "une"];

pub(super) const OF_TIME: &[&str] = &["temps", "plus", "moins"];

pub(super) const ARTICLES: &[&str] = &["des", "du", "de", "la", "le", "les", "1", "un", "une"];

#[rustfmt::skip]
pub(super) const NAME_LEADS: &[&str] = &[
    "le", "la", "les", "l", "celui", "celle", "du", "des", "de", "d", "au", "aux", "à", "mon", "ma",
    "pour", "rappel",
];

#[rustfmt::skip]
pub(super) const NO_ANSWER: &[&str] = &[
    "non", "mais", "plutôt", "plutot", "fait", "finalement", "pas", "et", "enfin", "pardon",
    "annule", "annuler", "euh", "sauf",
];

#[rustfmt::skip]
pub(super) const YES_OR_NONE: &[&str] = &[
    "oui", "ouais", "merci", "rien", "aucun", "aucune", "laisse", "tous", "toutes", "attends",
    "quoi", "bonjour",
];

#[rustfmt::skip]
pub(super) const CORRECTIONS: &[&str] = &[
    "non", "plutôt", "plutot", "finalement", "fait", "pardon", "mets", "met", "passe",
];

#[rustfmt::skip]
pub(super) const BESIDE_A_NUMBER: &[&str] = &[
    "ah", "oh", "euh", "heu", "mais", "en", "moi", "stp", "svp", "s", "il", "te", "plaît", "plait",
    "jarvis", "merci", "je", "voulais", "dire",
];

#[rustfmt::skip]
pub(super) const BESIDE_A_LENGTH: &[&str] = &[
    "de", "d", "et", "demi", "demie", "quart", "quarts", "dizaine", "quinzaine", "vingtaine",
    "trentaine", "petite", "petites", "bonne", "bonnes", "encore", "juste", "environ", "peu",
    "près", "à", "oui", "allez", "bah", "ben", "bon", "alors", "disons", "mettons", "coup", "du",
    "pour", "pendant",
];

pub(super) const ONE: &[&str] = &["un", "une"];

#[rustfmt::skip]
pub(super) const MORE_TIME_FIRST: &[(&[&str], bool)] = &[
    (&["plus", "de"], false), (&["moins", "de"], true),
];

pub(super) const HOUR_SIGNS: &[&str] = &[];

pub(super) const BEFORE_AN_AMOUNT: &[&str] = &["de", "d", "le", "la", "à"];

#[rustfmt::skip]
pub(super) const MORE_TAILS: &[&[&str]] = &[
    &["de", "plus"], &["en", "plus"], &["plus", "tard"], &["en", "rab"], &["de", "rab"],
    &["de", "rallonge"], &["supplémentaires"], &["supplémentaire"], &["supplementaires"],
    &["supplementaire"], &["autres"],
];

#[rustfmt::skip]
pub(super) const LESS_TAILS: &[&[&str]] = &[
    &["de", "moins"], &["en", "moins"], &["plus", "tôt"], &["plus", "tot"], &["plus", "court"],
];

pub(super) const HEADS: &[&str] = &["plus"];

#[rustfmt::skip]
pub(super) const MORE_TIME: &[&[&str]] = &[
    &["plus", "de"], &["de", "plus"], &["en", "plus"], &["moins", "de"], &["de", "moins"],
    &["en", "moins"],
];

pub(super) const RINGING: &[&[&str]] = &[&["qui", "sonne"], &["celui", "dans"]];

#[rustfmt::skip]
pub(super) const BETWEEN: &[&str] = &[
    "encore", "moi", "lui", "le", "la", "un", "une", "juste", "environ", "aussi", "au", "moins",
    "s", "il", "te", "plaît", "plait", "stp",
];

pub(super) const UNTIL: &[&[&str]] = &[&["jusqu", "à"]];

pub(super) const OFF: &[&str] = &[];

pub(super) const LESS: &[&str] = &["moins"];

pub(super) const NO_HEAD_AFTER: &[&str] = &["au"];

/// « Moins », as a minus sign is read.
pub(super) const MINUS_SIGN: &str = "moins";

/// « Plus », as a plus sign is read.
pub(super) const PLUS_SIGN: &str = " plus ";

/// « Un peu », which holds no number.
pub(super) const A_LITTLE: &str = "un peu ";

/// « Plus long », and the words it is read as.
pub(super) const LONGER: (&str, &str) = ("plus long", "de plus ");

#[rustfmt::skip]
pub(super) const BESIDE: &[&str] = &[
    "encore", "lui", "le", "la", "les", "l", "environ", "aussi", "ce", "au", "aux", "à", "de",
    "des", "d", "du", "réveil", "pourrais", "non", "celui", "besoin", "donne", "laisse", "laisser",
    "cuire", "hé",
];

pub(super) const JOINING: &[&str] = &["à", "ou", "voire", "et"];

pub(super) const LEADING: &[&str] = &["le", "la", "celui"];

#[rustfmt::skip]
pub(super) const TELLING: &[&str] = &[
    "ai", "c", "dit", "autre", "quoi", "suffit", "suffira", "ira", "sera", "serait", "montre",
    "fois",
];

pub(super) const NAMING: &[&str] = &["de", "du", "des", "d", "pour", "aux", "au", "à"];

#[rustfmt::skip]
pub(super) const NO_NAMES: &[&str] = &[
    "demain", "hier", "aujourd", "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi",
    "dimanche", "semaine", "semaines", "mois", "jour", "jours", "ans", "midi", "minuit", "matin",
    "soir", "soirée", "nuit", "texte", "nom", "titre", "liste", "trop", "pas", "plus", "moins",
    "tard", "tôt", "tot", "avant", "après", "apres", "avance", "arrière", "retard", "nouveau",
    "chaque", "tous", "toutes", "deux",
];

pub(super) const EITHER_WAY: &[&str] = &["décal", "decal"];

#[rustfmt::skip]
pub(super) const DIRECT: &[&str] = &[
    "moi", "lui", "encore", "juste", "au", "aux", "moins", "les", "donc", "environ", "peu", "près",
    "aussi", "stp", "s", "il", "te", "plaît", "plait", "jarvis", "à", "du",
];

#[rustfmt::skip]
pub(super) const NOT_WHOLE: &[&str] = &[
    "encore", "avant", "après", "apres", "et", "si", "pas", "trop", "arrête", "arrete", "montre",
];

pub(super) const STANDING_FOR: &[&str] = &["celui"];

pub(super) const OF_NAMED: &[&str] = &["de", "d"];

pub(super) const REMINDERS: &[&str] = &["rappel", "alarme"];

pub(super) const WAKE_UPS: &[&str] = &["réveil"];

pub(super) const DONE_ENDINGS: &[&str] = &["é", "ée", "és", "ées"];

pub(super) const SUBJECTS: &[&str] = &["le", "la", "les", "l", "ma", "mon"];

pub(super) const TOWARDS: &[&str] = &["au", "aux", "à"];

pub(super) const LATE: &[&str] = &["retard"];

pub(super) const DOUBLING: &[&str] = &["doubl"];

pub(super) const EITHER_TAKING: &[&str] = &[];

pub(super) const EITHER_TAKING_STARTS: &[&str] = &["avanc"];

pub(super) const AMOUNT_LINKS: &[&str] = &["d"];

pub(super) const OF: &[&str] = &["de"];

pub(super) const OF_ARTICLES: &[&str] = &["le", "la"];

#[rustfmt::skip]
pub(super) const BOUND: &[(&str, &[&str], &[&str])] = &[
    ("moins", &["au"], &[]), ("il", &["s"], &["me", "faut"]), ("ai", &[], &["besoin"]),
    ("que", &["ce"], &[]), ("est", &[], &["ce"]),
];

pub(super) const AFTER_THE_LENGTH: &[&str] = &["pour"];

pub(super) const DEFINITE_ARTICLES: &[&str] = &["le", "la", "les", "l"];

/// The verbs a change is written with again, and its units.
pub(super) const REMOVE_VERB: &str = "enlève";
pub(super) const ADD_VERB: &str = "rajoute";
pub(super) const ONE_MINUTE: &str = "minute";
pub(super) const MINUTES: &str = "minutes";
pub(super) const SECONDS: &str = "secondes";

pub(super) const LINKS: &[&str] = &["en", "par"];

pub(super) const UNIT_LINKS: &[&str] = &["sur", "pour"];

pub(super) const ENDS: &[&str] = &["à"];

#[rustfmt::skip]
pub(super) const CHANGING: &[&str] = &[
    "règl", "regl", "rempla", "modifi", "réduis", "reduis", "augment", "raccourc", "diminu",
    "baiss",
];

pub(super) const SHORTENING: &[&str] = &["réduis", "reduis", "raccourc", "diminu", "baiss"];

pub(super) const FROM: &[&str] = &["de", "d"];

#[rustfmt::skip]
pub(super) const TAKEN_BACK: &[&[&str]] = &[
    &["pas"], &["au", "lieu"], &["à", "la", "place"], &["plutôt", "que"],
];

pub(super) const YOU: &[&str] = &[];

pub(super) const TOLD: &[&str] = &["as", "est", "était", "pourquoi"];

pub(super) const BEFORE_THE_OLD: &[&str] = &["de", "d", "des", "les"];

pub(super) const DEFINITE_OR_MINE: &[&str] = &["le", "la", "mon"];

pub(super) const ADDING: &[&str] = &["ajout", "rajout"];

pub(super) const REMOVING: &[&str] = &["enlev", "enlèv", "retir", "supprim"];

#[rustfmt::skip]
pub(super) const RESIZING: &[&str] = &[
    "prolong", "rallong", "ralong", "allong", "along", "augment", "décal", "decal", "repouss",
    "recul", "avanc", "retard", "réduis", "reduis", "réduit", "reduit", "réduir", "reduir",
    "raccourc", "racourc", "diminu", "baiss", "doubl", "étend", "etend", "écourt", "ecourt",
    "reporte",
];

#[rustfmt::skip]
pub(super) const RESIZERS: &[&str] = &[
    "coupe", "manque", "pousse", "pousser", "monte", "vire", "ôte",
];

pub(super) const REACHING: &[&str] = &["à", "dans"];

#[rustfmt::skip]
pub(super) const SETTING: &[&str] = &[
    "mets", "met", "mettre", "mettez", "remets", "remet", "passe", "passer", "règle", "regle",
    "lance", "relance",
];

pub(super) const TYING: &[&str] = &["de", "d", "du"];

pub(super) const EXISTING: &[&str] = &["au", "à", "sur", "le", "mon"];

#[rustfmt::skip]
pub(super) const TAKING_OFF: &[&str] = &[
    "réduis", "reduis", "réduit", "reduit", "réduir", "reduir", "raccourc", "racourc", "diminu",
    "baiss", "écourt", "ecourt", "avanc", "coupe", "vire", "ôte",
];

pub(super) const LENGTHENING: &[&str] = &["prolong", "rallong", "ralong", "allong"];

pub(super) const ADD: &[&str] = &[];

pub(super) const CANCELLED_ARTICLES: &[&str] = &["le", "la", "mon", "ce"];

pub(super) const HAVING: &[&str] = &["ai"];

pub(super) const CANCELLING: &[&str] = &["coupe", "vire"];

#[rustfmt::skip]
pub(super) const PHRASES: &[(&str, &str)] = &[
    ("compte à rebours", "minuteur"), ("compte a rebours", "minuteur"), ("à peu près", "environ"),
    ("a peu pres", "environ"), ("au bout de", "dans"), ("quatrevin", "quatre-vin"),
    ("dixsept", "dix-sept"), ("dixhuit", "dix-huit"), ("dixneuf", "dix-neuf"),
    ("demiheure", "demi-heure"), ("dheure", "d'heure"), ("cart d'", "quart d'"),
    ("quar d'", "quart d'"), ("merci d'avance", "merci"), ("-quart", " quart"), ("°c", " degrés"),
    ("°f", " degrés"), ("°", " degrés"), ("''", " sec "), ("p'tit", "petit"), ("s'il", "stp"),
    (" s il ", " stp "),
];

#[rustfmt::skip]
pub(super) const FRACTION_SIGNS: &[(&str, &str)] = &[
    ("1/2", "demi"), ("½", "demi"), ("1/4", "1 quart"), ("¼", "1 quart"), ("3/4", "3 quarts"),
    ("¾", "3 quarts"),
];

pub(super) const SETTINGS: &[&str] = &["degré", "degrés", "degre", "degres"];

#[rustfmt::skip]
pub(super) const FEELINGS: &[&str] = &[
    "petit", "prochaine", "prochaines", "longue", "longs", "longues", "grande", "grandes", "ptit",
    "ptite", "ptits", "ptites", "petite", "petits", "petites", "bon", "bonne", "bons", "bonnes",
    "gros", "grosse", "grosses",
];

pub(super) const WHOLLY: &[&str] = &["tout", "toute", "toutes"];

pub(super) const ABOUT_ENDINGS: &[&str] = &["aine", "taine"];

pub(super) const A_BEFORE_ABOUT: &[&str] = &["une"];

pub(super) const ORDINAL_ENDINGS: &[&str] = &["e", "er", "ère", "ème", "eme"];

pub(super) const ABOUT_LINKS: &[&str] = &["de"];

pub(super) const AT: &[&str] = &["à"];

pub(super) const REACHED_AFTER: &[&str] = &["le", "la", "les", "minuteur"];

pub(super) const ARTICLES_OF_SECOND: &[&str] = &["un", "une", "le"];

pub(super) const ONE_MINUTES: &[&str] = &["un", "une"];

pub(super) const AFTER_FOUR: &[&str] = &[];

/// « Neuf », which `text2num` leaves alone where it may mean « new ».
pub(super) const NINE: (&str, &str) = ("neuf", "9");

/// « À » typed without its accent, and written right.
pub(super) const UNACCENTED_AT: (&str, &str) = ("a", "à");

/// « Seconde », the ordinal too.
pub(super) const SECOND: &str = "seconde";

/// « Et », after which « un » counts.
pub(super) const ET: &str = "et";

pub(super) const BEFORE_ONE: &[&str] = &["d"];

/// The « il » of « s'il te plaît », whose « s » is no second.
pub(super) const IL: &str = "il";

/// « Demi », which goes on with a number: « 1½ ».
pub(super) const DEMI: &str = "demi";
