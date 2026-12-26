//! « Je ne peux pas voir les images » : an answer that says Jarvis sees no
//! image, or opens no file, when Jarvis itself just told the user why this one
//! is not seen (ADR-0126). It is false once the « Fichiers » function is on.

use super::words::{normalize, starts_a_word};

/// What says that something cannot be done, before its verb. « Je n'ai pas pu
/// ouvrir » is not here: it tells of a try, which the user needs to know.
const CANNOT: &[&str] = &[
    "peux pas ",
    "peut pas ",
    "arrive pas à ",
    "parviens pas à ",
    "ai pas la capacité de ",
    "ai pas la capacité d'",
    "suis pas capable de ",
    "suis pas capable d'",
    "suis pas en mesure de ",
    "suis pas en mesure d'",
    "cannot ",
    "can't ",
    "don't have the ability to ",
    "do not have the ability to ",
    "not able to ",
    "unable to ",
];

/// The verbs of seeing a file, after [`CANNOT`]. « Je ne peux pas supprimer
/// la photo » says something else, which the user needs to know.
const SEE: &[&str] = &[
    "voir",
    "lire",
    "ouvrir",
    "accéder",
    "visualiser",
    "afficher",
    "décrire",
    "analyser",
    "traiter",
    "examiner",
    "regarder",
    "consulter",
    "see",
    "view",
    "read",
    "open",
    "access",
    "describe",
    "analyze",
];

/// How far the verb may be from [`CANNOT`], in words: « je ne peux pas
/// encore directement voir ».
const ADVERBS_MAX: usize = 2;

/// What says it with no verb of seeing after it.
const NOT_SEEN: &[&str] = &[
    "ai pas accès ",
    "ai pas d'accès ",
    "a pas accès ",
    "dispose pas ",
    "vois pas ",
    "vois aucun",
    "don't have access ",
    "do not have access ",
    "don't see ",
    "do not see ",
];

/// The starts of the words that name an image.
const IMAGES: &[&str] = &[
    "image",
    "photo",
    "capture",
    "picture",
    "screenshot",
    "visuel",
    "visual",
    "vision",
];

/// The starts of the words that name any file.
const FILES: &[&str] = &[
    "fichier",
    "pièce",
    "document",
    "contenu",
    "file",
    "attachment",
];

/// How the model explains itself: « Je suis un assistant qui ne traite pas les
/// fichiers visuels. »
const SELF: &[&str] = &[
    "je suis un assistant",
    "je suis une assistant",
    "je suis une ia",
    "i'm a voice assistant",
    "i am a voice assistant",
    "i'm a text-based",
    "i'm an ai",
    "i am an ai",
];

/// What comes before a denial or after it, whatever ends the clause.
const LEADS: &[&str] = &[
    "en tant qu'assistant",
    "tu m'as demandé",
    "je peux t'aider",
    "je ne peux pas te dire ce qu",
    "je peux cependant t'aider",
    "as a voice",
    "as an ai",
    "you asked",
    "i can help",
    "i can still help",
];

/// What goes with a denial, alone in its clause.
const AROUND: &[&str] = &[
    "",
    "désolé",
    "je suis désolé",
    "malheureusement",
    "pour le moment",
    "pour l'instant",
    "sorry",
    "i'm sorry",
    "unfortunately",
];

/// What starts a clause of its own.
const JOINS: &[&str] = &[
    ",", ";", ":", " mais ", " et ", " car ", " donc ", " but ", " and ", " so ",
];

/// The words before one more thing of a list: « des images et des fichiers ».
const PLURALS: &[&str] = &["des", "les", "de", "aux", "mes", "tes"];

/// What Jarvis told the user it could not see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::agent) enum Told {
    /// The images only: what the answer says of any other file, one of the
    /// request or one a tool found, is something else.
    Images,
    /// Every file of the request, and no other file was met in the turn.
    Files,
}

/// Whether `sentence` says that what `told` names is not seen, and nothing
/// else. One that says anything more stays whole: « Je ne peux pas voir
/// l'image, mais 12 fois 12 font 144. »
pub(in crate::agent) fn only_denies(sentence: &str, told: Told) -> bool {
    let sentence = normalize(sentence);
    let mut clauses = vec![sentence.as_str()];
    for join in JOINS {
        clauses = clauses.iter().flat_map(|part| part.split(join)).collect();
    }
    clauses.iter().any(|clause| denies(clause, told))
        && clauses
            .iter()
            .all(|clause| denies(clause, told) || goes_with_a_denial(clause))
}

/// Whether `clause`, normalized, says nothing the user would miss once the
/// denial beside it is not said.
fn goes_with_a_denial(clause: &str) -> bool {
    let clause = clause.trim_matches(|letter: char| !letter.is_alphanumeric());
    let starts = |known: &[&str]| known.iter().any(|start| clause.starts_with(start));
    let mut all = words(clause);
    let listed = all.next().is_some_and(|word| PLURALS.contains(&word)) && all.count() == 1;
    AROUND.contains(&clause)
        || listed
        || starts(SELF)
        || starts(LEADS)
        || cannot_see(clause).is_some()
}

/// Whether `clause`, normalized, says that what `told` names is not seen.
fn denies(clause: &str, told: Told) -> bool {
    let names = |text: &str| {
        words(text).any(|word| {
            let starts = |known: &[&str]| known.iter().any(|start| word.starts_with(start));
            starts(IMAGES) || (told == Told::Files && starts(FILES))
        })
    };
    let clause = clause.trim_start();
    cannot_see(clause).is_some_and(names)
        || after(clause, NOT_SEEN).is_some_and(names)
        || (SELF.iter().any(|start| clause.starts_with(start)) && names(clause))
}

/// What `clause` says after « je ne peux pas », when a verb of seeing follows.
fn cannot_see(clause: &str) -> Option<&str> {
    after(clause, CANNOT).filter(|rest| {
        words(rest)
            .take(ADVERBS_MAX + 1)
            .any(|word| SEE.contains(&word))
    })
}

/// What follows the first of `leads` that `clause` holds.
fn after<'a>(clause: &'a str, leads: &[&str]) -> Option<&'a str> {
    leads.iter().find_map(|lead| {
        let at = clause.find(lead)?;
        starts_a_word(clause, at).then(|| &clause[at + lead.len()..])
    })
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_that_only_denies_seeing_is_found() {
        // Most of these are what Qwen3.5-4B answered.
        for denial in [
            "Je ne peux pas voir les images que tu as attachées.",
            "Je suis un assistant vocal local, je ne peux pas accéder ou visualiser les fichiers \
             de ton système.",
            "Je suis un assistant vocal qui fonctionne sur ton ordinateur, et je n'ai pas accès \
             direct aux fichiers de ton système d'exploitation.",
            "Je n'ai pas accès aux fichiers que tu as attachés.",
            "Tu m'as demandé de les décrire, mais je n'ai pas accès à ces fichiers.",
            "Je ne peux pas voir le contenu de tes fichiers.",
            "Je suis un assistant vocal et je n'ai pas la capacité d'analyser les visuels.",
            "Je suis un assistant qui ne gère que des fichiers et des outils.",
            "Je suis une assistant virtuel qui ne peut pas traiter de fichiers visuels.",
            "I cannot see or describe the image you've attached.",
            "I don't have the ability to view images.",
            "Désolé, je ne peux pas encore ouvrir d’images et je ne peux pas les décrire.",
            "Pour le moment, je ne peux pas voir l'image.\n",
            "Je ne peux pas voir les images, mais je peux t'aider d'autres manières.",
            "Je ne peux pas lire l'image, car je n'ai pas accès à la vision.",
            "Je ne peux pas lire ce fichier car je ne dispose pas de capacités de vision.",
            "Je ne peux pas voir les images, donc je ne peux pas te dire ce qu'elles contiennent.",
            "I'm a text-based voice assistant and don't have the ability to view images.",
            "I'm sorry, but I can't open the picture.",
        ] {
            assert!(only_denies(denial, Told::Files), "{denial}");
        }
        assert!(only_denies("Je ne peux pas voir l'image.", Told::Images));
    }

    #[test]
    fn what_the_user_needs_to_know_stays() {
        for said in [
            "",
            "12 fois 12 font 144.",
            "Je ne peux pas supprimer cette photo.",
            "Je ne peux pas déplacer l'image sans voir le dossier.",
            "Je ne peux pas ouvrir Spotify.",
            "Je ne vois pas de rendez-vous demain.",
            "J'ai supprimé les notes, mais pas les photos.",
            "I deleted the notes but not the pictures.",
            "Je n'ai pas pu ouvrir le document : il est protégé par un mot de passe.",
            "Je suis une IA, je ne peux pas envoyer de mail.",
            "Je suis un assistant vocal local.",
            "Je ne peux pas voir l'image, mais la minuterie est lancée.",
            "Je ne peux pas voir l'image mais 12 fois 12 font 144.",
            "Je ne peux pas voir l'image, 12 fois 12 font 144.",
            "Je ne peux pas voir l'image et la minuterie est lancée.",
            "Je ne peux pas voir l'image, mais je peux t'aider : 12 fois 12 font 144.",
            "Je ne peux pas voir l'image : 12 fois 12 font 144.",
            "Malheureusement le mail n'est pas parti, et je ne peux pas voir l'image.",
        ] {
            assert!(!only_denies(said, Told::Files), "{said}");
        }
        // Said of a text beside the image.
        for said in [
            "Je ne vois pas de date dans ce fichier.",
            "Je ne peux pas lire le fichier notes.txt.",
        ] {
            assert!(!only_denies(said, Told::Images), "{said}");
        }
    }
}
