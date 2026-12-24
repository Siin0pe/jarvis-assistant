//! What the name of an attached file says of it, before anything opens it,
//! and what the words beside it are about.

/// The extensions of the images a tool may show. An image under another name
/// is still read, by the tool the model calls.
const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "gif", "bmp"];

/// The name of the file at `path`, on either system's paths.
pub(super) fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The extension of the file `path` names, on either system's paths; `None`
/// for a name with no dot, or whose only dot comes first (`.gitignore`).
pub(super) fn extension(path: &str) -> Option<&str> {
    let (stem, extension) = file_name(path).rsplit_once('.')?;
    (!stem.is_empty() && !extension.is_empty()).then_some(extension)
}

/// Whether `path` is named as an image.
pub(crate) fn is_image(path: &str) -> bool {
    extension(path).is_some_and(|extension| {
        IMAGE_EXTENSIONS
            .iter()
            .any(|known| known.eq_ignore_ascii_case(extension))
    })
}

/// The screen, as a request names it.
const SCREEN: [&str; 7] = [
    "écran", "écrans", "ecran", "screen", "screens", "moniteur", "monitor",
];

/// What makes « écran » a picture of it when it comes before: « capture
/// d'écran », « une photo de mon écran », « fond d'écran ».
const PICTURES: [&str; 12] = [
    "capture",
    "captures",
    "copie",
    "fond",
    "image",
    "images",
    "photo",
    "photos",
    "picture",
    "pictures",
    "background",
    "shot",
];

/// What makes « screen » a picture of it when it comes after.
const PICTURES_AFTER: [&str; 4] = ["shot", "shots", "capture", "captures"];

/// What sets the screen aside: « pas mon écran ».
const NOT: [&str; 3] = ["pas", "non", "not"];

/// What ties a picture to the screen it shows. « Capture mon écran » has
/// none: it asks for the screen.
const OF: [&str; 4] = ["d", "de", "du", "of"];

/// The other words that may stand before the screen.
const ARTICLES: [&str; 9] = ["l", "le", "mon", "ton", "notre", "the", "my", "your", "our"];

/// Whether `text`, sent with an image, asks about the screen too (« compare
/// avec mon écran »). « Décris cette capture d'écran » is about the image, as
/// is « je parle de l'image, pas de mon écran ».
pub(super) fn names_the_screen(text: &str) -> bool {
    let text = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words.iter().enumerate().any(|(at, word)| {
        SCREEN.contains(word)
            && !set_aside(&words[..at])
            && !words
                .get(at + 1)
                .is_some_and(|word| PICTURES_AFTER.contains(word))
    })
}

/// Whether `before`, the words that lead to the screen, make it a picture of
/// the screen, or say that it is not the subject.
fn set_aside(before: &[&str]) -> bool {
    let mut tied = before.last().is_some_and(|word| !ARTICLES.contains(word));
    for word in before.iter().rev() {
        if OF.contains(word) {
            tied = true;
        } else if !ARTICLES.contains(word) {
            return NOT.contains(word) || (tied && PICTURES.contains(word));
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_names_the_screen_not_a_picture_of_it() {
        for text in [
            "Compare cette image avec mon écran",
            "Est-ce que c'est la même chose à l'ÉCRAN ?",
            "Compare la capture avec l'écran",
            "Does it look like what is on my screen?",
            "Capture mon écran et compare-le à cette image",
            "Cette image ne s'affiche pas sur mon écran",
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
        ] {
            assert!(!names_the_screen(text), "{text}");
        }
    }

    #[test]
    fn an_extension_is_what_follows_the_names_last_dot() {
        for (path, expected) in [
            (r"C:\Users\me.doe\Photo 1.PNG", Some("PNG")),
            ("/home/me/archive.tar.gz", Some("gz")),
            ("/home/me.doe/notes", None),
            ("/home/me/.gitignore", None),
            ("/home/me/draft.", None),
        ] {
            assert_eq!(extension(path), expected, "{path}");
        }
        assert!(is_image("/home/me/a.JPeG"));
        assert!(!is_image("/home/me/png"));
    }
}
