//! French words the follow-up rule reads, folded as the direct commands
//! fold them: lower case, without accents, apostrophes written `'`.

/// The second person singular: someone speaks to Jarvis (« tu peux »,
/// « dis-moi ce que tu en penses », « et toi ? »).
pub(super) const YOU: &[&str] = &["tu", "te", "toi", "ton", "ta", "tes"];

/// French has no verb before « you »: that shape is English.
pub(super) const ASKS_YOU: &[&str] = &[];

/// The words of a request said politely.
pub(super) const PLEASE: &[&str] = &["plait", "stp"];

/// The words that may come before a request's verb at the head of a reply:
/// « et mets un minuteur », « ok, ouvre-le ».
pub(super) const FILLERS: &[&str] = &[
    "et",
    "alors",
    "ok",
    "okay",
    "oui",
    "non",
    "bon",
    "puis",
    "maintenant",
    "aussi",
    "ensuite",
    "d'accord",
    "parfait",
    "super",
    "merci",
];

/// Sounds a recognizer writes for a hesitation, a breath or a noise of the
/// room: never a request on their own.
pub(super) const SOUNDS: &[&str] = &[
    "euh", "heu", "hum", "hmm", "mmh", "mh", "hm", "ah", "oh", "eh", "hein", "bah", "ben", "pff",
];

/// The verbs a request to Jarvis starts with, in the imperative said to one
/// person (« mets un minuteur », « ouvre Firefox »). The forms said to an
/// audience (« regardez », « abonnez-vous ») are not here: a video speaks
/// that way.
pub(super) const IMPERATIVES: &[&str] = &[
    "ajoute",
    "allume",
    "annule",
    "appelle",
    "affiche",
    "augmente",
    "baisse",
    "calcule",
    "change",
    "cherche",
    "continue",
    "coupe",
    "cree",
    "decris",
    "dis",
    "donne",
    "ecris",
    "efface",
    "enleve",
    "envoie",
    "eteins",
    "explique",
    "fais",
    "ferme",
    "garde",
    "joue",
    "lance",
    "lis",
    "liste",
    "mets",
    "monte",
    "montre",
    "note",
    "ouvre",
    "programme",
    "propose",
    "rappelle",
    "recommence",
    "redis",
    "regle",
    "remets",
    "reponds",
    "reprends",
    "resume",
    "retiens",
    "supprime",
    "traduis",
    "trouve",
    "verifie",
];

/// Words of five letters or more that any talk holds, whatever its subject:
/// two sentences that share only these share no subject.
pub(super) const COMMON: &[&str] = &[
    "alors",
    "apres",
    "aussi",
    "autre",
    "autres",
    "avant",
    "avoir",
    "beaucoup",
    "bonjour",
    "chose",
    "choses",
    "celle",
    "celui",
    "cette",
    "comme",
    "comment",
    "contre",
    "depuis",
    "encore",
    "ensuite",
    "ensemble",
    "entre",
    "etait",
    "etaient",
    "faire",
    "jamais",
    "juste",
    "leurs",
    "maintenant",
    "merci",
    "notre",
    "parce",
    "pendant",
    "personne",
    "pourquoi",
    "pourtant",
    "quand",
    "quelle",
    "quelles",
    "quelque",
    "quelques",
    "selon",
    "seulement",
    "toujours",
    "toute",
    "toutes",
    "vraiment",
    "votre",
    "voila",
    "voici",
];
