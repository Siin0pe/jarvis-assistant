//! The words the call rule reads around « Jarvis », French and English
//! together, case folded and without accents (`crate::words::fold`).
//!
//! The two languages share one list each: a transcript's language comes
//! from the recognizer, which can be wrong on a short phrase, and
//! no word of one list changes meaning in the other at the place the rule
//! reads it. The French lists were written against Nemotron's transcripts
//! on the reference machine; the English lists follow the same roles.

/// Spellings of the name a recognizer writes, once repeated letters are
/// reduced (« Jarvisse » is `jarvise`), after `j` or `dj` and `arv`:
/// « Jarvis », « Jarvisse » (a French spelling of the name),
/// « Jarvi » (how the French voices say « Jarvis »),
/// « Jarvys », « Jarviz », « Jarvie », « Jarvist », « Jarves », « Jarvez ».
pub(super) const NAME_ENDINGS: &[&str] = &[
    "i", "is", "ise", "iz", "y", "ys", "ie", "ix", "ice", "ist", "iste", "es", "ez",
];

/// Other spellings of the name Nemotron writes, once repeated letters are
/// reduced (« J'avvis » is `javis`); « J'arvis » is read as one word,
/// `jarvis` (ADR-0080).
pub(super) const SPELLINGS: &[&str] = &["javis", "jardis", "janvis"];

/// Sounds a recognizer writes for the « dj » of a half-heard « Jarvis »,
/// before `a`, an optional `r`, `v` and an ending of [`NAME_ENDINGS`]:
/// « Travis », « Tavis », « Charvis », « Garvis », « Zarvis », « Parvis »,
/// « Chavez ». Such a word is a real name or word elsewhere, so it counts
/// only where a call stands: first in the sentence, and followed by a
/// comma or by a word of [`REQUEST_OPENERS`]; or said alone, the whole
/// text, with a first sound of [`HEARD_ALONE_ONSETS`]. The vowel is always `a`: « Gervais » and
/// « Jervis » are never the name, nor « J'arrive » (no `v`) or « Davis »
/// (a `d` alone).
pub(super) const HEARD_ONSETS: &[&str] = &["tch", "ch", "sh", "tr", "dr", "t", "g", "z", "p"];

/// The first sounds of [`HEARD_ONSETS`] whose word counts said alone, the
/// whole text (« Charvis. », « Parvis ? »): the recognizer writes the name
/// said alone that way. « Travis » said alone is a first name, never the
/// name: `t`, `tr`, `dr`, `g` and `z` need a comma or a request after them.
pub(super) const HEARD_ALONE_ONSETS: &[&str] = &["tch", "ch", "sh", "p"];

/// Words that open a request right after a half-heard name with no comma
/// between them: « Travis qu'elle heure… » for « Jarvis, quelle heure… »,
/// « Travis what time is it ». Question words and orders only, never a
/// verb of [`AFTER_MENTION`]: « Travis called last night » speaks of
/// someone.
pub(super) const REQUEST_OPENERS: &[&str] = &[
    // French.
    "quel", "quelle", "quels", "quelles", "qu", "quoi", "quand", "comment", "combien", "pourquoi",
    "peux", "pourrais", "mets", "allume", "eteins", "lance", "ouvre", "ferme", "joue", "rappelle",
    "montre", "cherche", "donne", "augmente", "baisse", "arrete", "coupe", "envoie", "ajoute",
    "lis", "raconte", "explique", "fais", // English.
    "what", "whats", "when", "where", "why", "who", "how", "which", "play", "turn", "set", "open",
    "close", "stop", "start", "show", "find", "search", "tell", "give", "remind", "read", "add",
    "send", "pause", "put", "check",
];

/// Short words a recognizer glues before the name (« Heyjarvis »,
/// « Okjarvis »).
pub(super) const GLUED: &[&str] = &[
    "hey", "he", "eh", "ok", "oke", "okay", "okei", "oui", "et", "dis", "di", "yo",
];

/// Short words that may stand before a call without making it a mention:
/// « Euh, dis Jarvis… », « Hey Jarvis », « OK Jarvis ». Any spelling of
/// « oui » or « non » (`ShortAnswer`) counts too (« Ouais Jarvis »).
pub(super) const INTERJECTIONS: &[&str] = &[
    // French.
    "euh",
    "eh",
    "he",
    "hey",
    "ho",
    "oh",
    "ah",
    "bah",
    "ben",
    "bon",
    "alors",
    "oui",
    "non",
    "ok",
    "okay",
    "dis",
    "dites",
    "moi",
    "allo",
    "salut",
    "bonjour",
    "bonsoir",
    "coucou",
    "tiens",
    "ecoute",
    "pardon",
    "hm",
    "hmm",
    "mais",
    "et",
    "donc",
    "di",
    "dit",
    "oke",
    "okei",
    "okey",
    "voila",
    "allez",
    "bref",
    "attends",
    // English.
    "hi",
    "hello",
    "um",
    "uh",
    "er",
    "erm",
    "so",
    "well",
    "yes",
    "no",
    "yeah",
    "yep",
    "nope",
    "please",
    "excuse",
    "me",
    "sorry",
    "say",
    "listen",
    "and",
    "but",
    "right",
    "alright",
    "yo",
    "good",
    "morning",
    "evening",
    "afternoon",
];

/// Greetings that are themselves what the user says to Jarvis when nothing
/// follows the name: « Bonjour Jarvis. » greets him. A « oui » or « non »
/// (`ShortAnswer`) counts the same way: « Oui Jarvis. » answers a card or a
/// question of Jarvis. Not « OK »: « OK Jarvis » is a wake phrase, the
/// request comes next.
pub(super) const GREETINGS: &[&str] = &[
    "bonjour", "bonsoir", "salut", "coucou", "hi", "hello", "good", "morning", "evening",
];

/// Words that, right before the name and without a comma, make it a
/// mention: « à Jarvis », « que Jarvis », « to Jarvis », « ask Jarvis ».
pub(super) const BEFORE_MENTION: &[&str] = &[
    // French, « dit » included: « j'ai dit Jarvis ».
    "a", "au", "aux", "de", "d", "du", "des", "que", "qu", "avec", "pour", "par", "sur", "chez",
    "le", "la", "les", "l", "comme", "sans", "contre", "entre", "vers", "selon", "dont", "ce",
    "cet", "mon", "ton", "son", "notre", "votre", "leur", "ou", "si", "dit", // English.
    "to", "with", "for", "by", "of", "about", "from", "at", "on", "that", "the", "an", "my",
    "your", "his", "her", "our", "their", "its", "this", "like", "than", "as", "without", "if",
    "whether", "ask", "asked", "tell", "told", "use", "using", "called", "named", "say", "said",
];

/// Verbs that, right after the name and without a comma, make the name the
/// subject of a sentence about Jarvis: « Jarvis dit », « Jarvis is ». Not
/// those that can be an order (« Jarvis note ça », « Jarvis tell me »): at
/// the head of a sentence, that is a call. Nor those that start a request
/// (« Jarvis y a-t-il… », « Jarvis en quelle année… », « Jarvis never
/// mind »).
pub(super) const AFTER_MENTION: &[&str] = &[
    // French.
    "dit",
    "disait",
    "a",
    "avait",
    "aura",
    "est",
    "etait",
    "sera",
    "fait",
    "faisait",
    "pense",
    "peut",
    "pourrait",
    "sait",
    "va",
    "allait",
    "veut",
    "voulait",
    "doit",
    "devrait",
    "ne",
    "n",
    "aime",
    "comprend",
    "marche",
    "plante",
    "bugue",
    "entend",
    "connait",
    "semble",
    "s",
    "se",
    "m",
    "nous",
    "lui",
    // English; `s` (« Jarvis's », « Jarvis' s ») is in the French part.
    "says",
    "said",
    "is",
    "was",
    "will",
    "would",
    "can",
    "could",
    "does",
    "did",
    "doesn",
    "didn",
    "isn",
    "wasn",
    "has",
    "had",
    "knows",
    "thinks",
    "wants",
    "likes",
    "understands",
    "works",
    "crashed",
    "seems",
    "gets",
    "got",
    "might",
    "should",
    "must",
    "always",
    "keeps",
    "answered",
    "heard",
    "told",
];

/// English auxiliaries that open a question when a subject follows them
/// at the head of the sentence: « Jarvis is it raining », « Jarvis will it
/// be long ». Not « Jarvis said it… », a sentence about him.
pub(super) const AUXILIARIES: &[&str] = &[
    "is", "was", "will", "would", "can", "could", "does", "did", "has", "should", "might", "must",
];

/// English subjects that make an [`AUXILIARIES`] after the name a question.
pub(super) const INVERTED_SUBJECTS: &[&str] = &["it", "there", "i", "we", "he", "she", "they"];

/// French subjects that make the verb after the name a question when a
/// hyphen joins them: « Jarvis est-ce que… », « Jarvis peut-on… ». Not
/// « il » or « elle »: in « Jarvis a-t-il planté ? » they repeat Jarvis,
/// and the question is about him.
pub(super) const HYPHENATED_SUBJECTS: &[&str] = &["ce", "on", "je", "tu"];

/// The second person: the sentence speaks to someone. Not the « t » of
/// « t'a », which English « doesn't » writes too.
pub(super) const YOU: &[&str] = &[
    "tu", "toi", "te", "ton", "ta", "tes", "vous", "votre", "vos", "you", "your", "yours",
    "yourself",
];
