//! Whether the words sent with an image ask about the screen too (ADR-0126).
//!
//! « Screen » and « écran » name pictures of a screen as often as the screen:
//! the words around them tell which.

/// The screen, as a request names it.
const SCREEN: [&str; 7] = [
    "écran", "écrans", "ecran", "screen", "screens", "moniteur", "monitor",
];

/// What makes « écran » a picture of it when it comes before: « capture de
/// l'écran », « une photo de mon écran ».
const PICTURES: [&str; 14] = [
    "capture",
    "captures",
    "copie",
    "fond",
    "image",
    "images",
    "impression",
    "photo",
    "photos",
    "picture",
    "pictures",
    "screenshot",
    "background",
    "shot",
];

/// What makes « screen » a picture of it when it comes after, and the crash
/// known as the blue screen, which is on a photo of it.
const PICTURES_AFTER: [&str; 6] = ["shot", "shots", "capture", "captures", "bleu", "bleus"];

/// What sets aside the screen it comes before: « pas mon écran », « a blue
/// screen », « cet écran », the one on the image, and « en plein écran », a way
/// to show something.
const ASIDE: [&str; 15] = [
    "pas", "non", "not", "blue", "ce", "cet", "ces", "this", "these", "un", "des", "a", "an",
    "plein", "full",
];

/// The French words that make « screen » a capture: « le screen ».
const FRENCH: [&str; 9] = ["le", "les", "mon", "mes", "ton", "tes", "du", "de", "au"];

/// What ties a picture to the screen it shows. « Capture mon écran » has
/// none: it asks for the screen.
const OF: [&str; 4] = ["d", "de", "du", "of"];

/// The other words that may stand before the screen.
const ARTICLES: [&str; 9] = ["l", "le", "mon", "ton", "notre", "the", "my", "your", "our"];

/// What asks for a capture, not one the user made (« j'ai pris une capture »).
const TAKE: [&str; 9] = [
    "fais", "faire", "faites", "refais", "prends", "prendre", "prenez", "reprends", "take",
];

/// The words that may stand between [`TAKE`] and [`CAPTURE`].
const TAKEN: [&str; 7] = ["moi", "une", "a", "another", "autre", "nouvelle", "new"];

/// The capture asked for.
const CAPTURE: [&str; 5] = ["capture", "captures", "screenshot", "screen", "screens"];

/// What an attached image is compared with: « avec l'image de mon écran ».
const WITH: [&str; 3] = ["avec", "with", "to"];

/// Whether `text`, sent with an image, asks about the screen too (« compare
/// avec mon écran »). « Décris cette capture d'écran » is about the image, as
/// is « je parle de l'image, pas de mon écran ».
pub(in crate::agent) fn names_the_screen(text: &str) -> bool {
    let text = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.iter().enumerate().any(|(at, word)| {
        let (before, after) = (&words[..at], &words[at + 1..]);
        (TAKE.contains(word) && takes_a_capture(after))
            || (SCREEN.contains(word)
                && !is_a_capture(word, before)
                && !set_aside(before)
                && !after
                    .first()
                    .is_some_and(|word| PICTURES_AFTER.contains(word)))
    })
}

/// Whether `after`, the words that follow « fais », name a capture to take.
fn takes_a_capture(after: &[&str]) -> bool {
    after
        .iter()
        .find(|word| !TAKEN.contains(word))
        .is_some_and(|word| CAPTURE.contains(word))
}

/// Whether `word` is « screen » said in French, a capture: « le screen », or
/// « Screen de mon appli », which opens the request.
fn is_a_capture(word: &str, before: &[&str]) -> bool {
    word.starts_with("screen") && before.last().is_none_or(|word| FRENCH.contains(word))
}

/// Whether `before`, the words that lead to the screen, make it a picture of
/// the screen, or say that it is not the subject.
fn set_aside(before: &[&str]) -> bool {
    // « Impression d'écran », « combien d'écrans »: no screen of the user's.
    if before.last() == Some(&"d") {
        return true;
    }
    let Some(at) = before
        .iter()
        .rposition(|word| !OF.contains(word) && !ARTICLES.contains(word))
    else {
        return false;
    };
    let (word, between) = (before[at], &before[at + 1..]);
    if ASIDE.contains(&word) {
        return true;
    }
    let tied = between.is_empty() || between.iter().any(|word| OF.contains(word));
    tied && PICTURES.contains(&word) && !compared_with(&before[..at])
}

/// Whether `before`, the words that lead to a picture of the screen, compare
/// the attached image with it.
fn compared_with(before: &[&str]) -> bool {
    matches!(before, [.., with, "l" | "la" | "the"] if WITH.contains(with))
}

#[cfg(test)]
mod tests {
    use super::names_the_screen;

    #[test]
    fn a_request_names_the_screen_not_a_picture_of_it() {
        for text in [
            "Compare cette image avec mon écran",
            "Est-ce que c'est la même chose à l'ÉCRAN ?",
            "Compare la capture avec l'écran",
            "Does it look like what is on my screen?",
            "Capture mon écran et compare-le à cette image",
            "Cette image ne s'affiche pas sur mon écran",
            "Fais une capture d'écran et compare-la à cette image",
            "Prends une nouvelle capture et compare",
            "Take a screenshot and compare it with this image",
            "Compare cette image avec l'image de mon écran",
            "Is it the same as what is on screen?",
        ] {
            assert!(names_the_screen(text), "{text}");
        }
        for text in [
            "",
            "Sur cette image tu vois quoi",
            "Décris cette capture d'écran",
            "C'est une capture de mon écran, tu vois quoi ?",
            "Ce fond d’écran est beau ?",
            "What is in this screenshot?",
            "Describe this screen shot",
            "Voilà une image de mon écran, tu vois quoi ?",
            "What is in this photo of my screen?",
            "Je parle de l'image, pas de mon écran",
            "The picture, not the screen",
            "C'est quoi ce screen ?",
            "Explique le screen",
            "Voici un screen de mon appli",
            "Screen de mon appli, tu en penses quoi ?",
            "C'est quoi cet écran bleu ?",
            "Pourquoi j'ai l'écran bleu ?",
            "What is this blue screen?",
            "Décris cette impression d'écran",
            "Combien d'écrans il y a sur cette photo ?",
            "Fais une description de cette capture d'écran",
            "Take a look at this screenshot",
            "J'ai pris une capture d'écran, tu vois quoi ?",
            "Mets la fenêtre en plein écran et décris cette image",
            "Go full screen, then describe this picture",
        ] {
            assert!(!names_the_screen(text), "{text}");
        }
    }
}
