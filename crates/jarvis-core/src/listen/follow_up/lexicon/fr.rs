//! French words the follow-up rule reads, folded as the direct commands
//! fold them: lower case, without accents, apostrophes written `'`.

/// Sounds a recognizer writes for a hesitation, a breath or a noise of the
/// room: never a request on their own.
pub(super) const SOUNDS: &[&str] = &[
    "euh", "heu", "hum", "hmm", "mmh", "mh", "hm", "ah", "oh", "eh", "hein", "bah", "ben", "pff",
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
