//! « Je ne peux pas voir les images » : an answer that says Jarvis sees no
//! image, or opens no file, when Jarvis itself just told the user why this one
//! is not seen (ADR-0126). It is false once the « Fichiers » function is on.
//!
//! A sentence is left out only when every word of it is one of [`KNOWN`]: a
//! name, a number, another program or another thing to do is what the user
//! needs to know, and keeps it whole.

use super::words::{normalize, starts_a_word};

/// What says that Jarvis cannot do something, before its verb. « Je n'ai pas
/// pu ouvrir » is not here: it tells of a try, which the user needs to know.
const CANNOT: &[&str] = &[
    "je ne peux pas ",
    "je n'arrive pas à ",
    "je ne parviens pas à ",
    "je n'ai pas la capacité de ",
    "je n'ai pas la capacité d'",
    "je ne suis pas capable de ",
    "je ne suis pas capable d'",
    "je ne suis pas en mesure de ",
    "je ne suis pas en mesure d'",
    "i cannot ",
    "i can't ",
    "i don't have the ability to ",
    "i do not have the ability to ",
    "i'm not able to ",
    "i am not able to ",
    "i'm unable to ",
    "i am unable to ",
    "i'm currently not able to ",
    "i am currently not able to ",
    "i'm currently unable to ",
    "i am currently unable to ",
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
const NO_ACCESS: &[&str] = &[
    "je n'ai pas accès ",
    "je n'ai pas d'accès ",
    "je ne dispose pas ",
    "i don't have access ",
    "i do not have access ",
];

/// What says that nothing is seen: a result, once a tool looked for it.
const NOT_SEEN: &[&str] = &[
    "je ne vois pas ",
    "je ne vois aucun",
    "i don't see ",
    "i do not see ",
];

/// The words that name an image, without the « s » of the plural.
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

/// The words that name any file, without the « s » of the plural.
const FILES: &[&str] = &["fichier", "pièce", "document", "file", "attachment"];

/// What says that someone can do something.
const CAN: &[&str] = &["peux", "peut", "can"];

/// What follows [`CAN`] in an offer that says nothing: « je peux cependant
/// t'aider ». « Tu peux me la décrire » says what to do.
const HELP: &[&str] = &["aider", "help"];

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

/// What makes of [`SELF`] a denial.
const NEGATIONS: &[&str] = &[" ne ", " n'", " not ", "n't ", " only "];

/// The other words of a sentence that only denies: what Jarvis is, why it does
/// not see, and an offer to help that says nothing of how.
#[rustfmt::skip]
const KNOWN: &[&str] = &[
    // French
    "je", "j", "ne", "n", "pas", "peux", "peut", "ai", "suis", "es", "est", "en", "de", "d",
    "des", "du", "le", "la", "les", "l", "un", "une", "que", "qu", "qui", "ce", "cet", "cette",
    "ces", "c", "tu", "t", "te", "m", "as", "à", "a", "aux", "au", "mes", "mon", "ma",
    "tes", "ton", "ta", "elle", "il", "y", "et", "ou", "ni", "mais", "car", "donc", "comme",
    "tant", "aucun", "aucune", "non", "plus", "encore", "directement", "actuellement",
    "malheureusement", "désolé", "cependant", "pour", "moment", "instant", "sur", "dans",
    "capable", "capacité", "mesure", "arrive", "parviens", "accès", "direct", "dispose", "vois",
    "joint", "jointe", "attaché", "attachée", "envoyé", "envoyée", "partagé", "partagée",
    "fourni", "fournie", "demandé", "contenu", "contient", "contiennent", "montre", "montrent",
    "dire", "aider", "autre", "manière", "façon", "chose", "gère", "traite", "fonctionne",
    "assistant", "assistante", "ia", "vocal", "vocale", "virtuel", "virtuelle", "local",
    "locale", "texte", "outil", "ordinateur", "système", "exploitation", "écran",
    // English
    "i", "am", "an", "can", "cannot", "not", "don", "do", "have", "the", "this", "that", "these",
    "those", "you", "ve", "your", "my", "to", "of", "any", "in", "for", "from", "it", "they",
    "and", "or", "but", "so", "since", "because", "as", "able", "unable", "ability", "capability",
    "currently", "directly", "sorry", "unfortunately", "however", "help", "with", "other", "way",
    "something", "else", "still", "attached", "shared", "sent", "provided", "uploaded", "asked",
    "content", "contain", "show", "voice", "text", "based", "only", "ai", "computer", "system",
];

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
/// l'image, mais 12 fois 12 font 144. » A question stays too, a quote, a line
/// that starts a list, and one end of a passage in bold.
pub(in crate::agent) fn only_denies(sentence: &str, told: Told) -> bool {
    let sentence = normalize(sentence);
    let names = |word| holds(IMAGES, word) || (told == Told::Files && holds(FILES, word));
    let known = |word| names(word) || holds(KNOWN, word) || holds(SEE, word);
    let bold = sentence.matches("**").count();
    !sentence.contains(['?', '«', '»', '"', '“', '”'])
        && !sentence.trim_end().ends_with(':')
        && bold.is_multiple_of(2)
        && denies(&sentence, told)
        && !offers(&sentence)
        && words(&sentence).any(names)
        && words(&sentence).all(known)
}

/// Whether `sentence`, normalized, says of Jarvis that it does not see.
fn denies(sentence: &str, told: Told) -> bool {
    let is_there = |leads: &[&str]| after(sentence, leads).next().is_some();
    let cannot_see = after(sentence, CANNOT).any(|rest| {
        words(rest)
            .take(ADVERBS_MAX + 1)
            .any(|word| SEE.contains(&word))
    });
    cannot_see
        || is_there(NO_ACCESS)
        || (told == Told::Files && is_there(NOT_SEEN))
        || (is_there(SELF) && NEGATIONS.iter().any(|negation| sentence.contains(negation)))
}

/// Whether `sentence`, normalized, says what someone can do about it.
fn offers(sentence: &str) -> bool {
    let words: Vec<&str> = words(sentence).collect();
    words.iter().enumerate().any(|(at, word)| {
        let next = words.iter().skip(at + 1);
        CAN.contains(word)
            && !match next.clone().next() {
                Some(&"pas" | &"not") => true,
                Some(&"t") if *word == "can" => true,
                _ => next.take(ADVERBS_MAX + 1).any(|word| HELP.contains(word)),
            }
    })
}

/// What follows each of `leads` that `sentence` holds.
fn after<'a>(sentence: &'a str, leads: &[&str]) -> impl Iterator<Item = &'a str> {
    leads.iter().filter_map(|lead| {
        let at = sentence.find(lead)?;
        starts_a_word(sentence, at).then(|| &sentence[at + lead.len()..])
    })
}

/// Whether `list` holds `word`, or what it is the plural of.
fn holds(list: &[&str], word: &str) -> bool {
    list.contains(&word)
        || word
            .strip_suffix('s')
            .is_some_and(|one| list.contains(&one))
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
            "I'm sorry, but I'm currently unable to view the image.",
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
            "Je ne peux pas voir l'image — 12 fois 12 font 144.",
            "Je ne peux pas voir l'image (12 fois 12 font 144).",
            "Je ne peux pas voir l'image, mais je peux t'aider avec le calcul 12 × 12 = 144.",
            "I can't see the image, but I can help with 12 times 12 which is 144.",
            // Another program, in an answer about an error on the screen.
            "Cette erreur signifie que Windows ne peut pas lire le fichier.",
            "This error means Windows cannot open the file.",
            "WhatsApp n'a pas accès à tes photos.",
            "L'application ne peut pas ouvrir l'image.",
            "Je ne peux pas ouvrir Photoshop.",
            // Another thing asked, and refused.
            "Je ne peux pas voir l'image et je ne peux pas lire tes mails.",
            "I can't see the image, and I can't access your calendar.",
            "Je n'ai pas accès au contenu de ton agenda.",
            "Je suis un assistant vocal qui peut ouvrir tes fichiers.",
            "Je ne peux pas voir l'image, tu peux me la décrire ?",
            // What can be done about it.
            "Je ne peux pas voir l'image, mais tu peux me dire ce qu'elle contient.",
            "I can't see the image, but you can describe it to me.",
            "I can't see the image, so describe it to me.",
            "Je ne peux pas voir l'image, mais je peux regarder ton écran.",
            "I can't view images, but I can read text files.",
            "Je ne peux pas voir l'image, mais je peux t'aider d'autres manières :",
            // Of someone else, quoted, or cut in the middle of the bold.
            "Unable to open the file",
            "You don't have the ability to open this file.",
            "« I can't open the file. »",
            "**Je ne peux pas voir l'image.",
        ] {
            assert!(!only_denies(said, Told::Files), "{said}");
        }
        // Said of a text beside the image, or of what a tool looked for.
        for said in [
            "Je ne vois aucune photo dans ce dossier.",
            "Je ne vois pas d'image dans ce document.",
            "Je ne vois aucune photo.",
            "I don't see any pictures.",
            "Je ne vois pas de date dans ce fichier.",
            "Je ne peux pas lire le fichier notes.txt.",
        ] {
            assert!(!only_denies(said, Told::Images), "{said}");
        }
    }
}
