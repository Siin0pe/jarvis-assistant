//! What Jarvis says of itself in an answer about files the core opened
//! (`Given::Files`): neither what it quotes from them, nor that it opened
//! them, which is true.

/// How an answer says it opened something, French then English.
const OPENED: [&str; 4] = [
    "j'ai ouvert ",
    "i've opened ",
    "i have opened ",
    "i opened ",
];

/// The words before the file it opened.
const DETERMINERS: [&str; 10] = [
    "le ", "la ", "l'", "les ", "ton ", "ta ", "tes ", "ce ", "the ", "your ",
];

/// The file, as an answer names it: the start of the word, plural or not.
const FILES: [&str; 13] = [
    "document",
    "fichier",
    "image",
    "photo",
    "pièce",
    "pdf",
    "texte",
    "tableau",
    "cours",
    "file",
    "picture",
    "attachment",
    "text",
];

/// `sentence`, normalized, up to what it quotes, without its « j'ai ouvert »
/// when a file follows it: « j'ai ouvert Spotify » stays.
pub(super) fn own_words(sentence: &str) -> String {
    let said = sentence.split(['«', '"', '“']).next().unwrap_or_default();
    let mut own = said.to_owned();
    for opened in OPENED {
        if let Some((before, after)) = said.split_once(opened)
            && opens_with_a_file(after)
        {
            own = format!("{before}{after}");
        }
    }
    own
}

/// Whether `text` opens with a determiner, then a file.
fn opens_with_a_file(text: &str) -> bool {
    DETERMINERS
        .iter()
        .filter_map(|determiner| text.strip_prefix(determiner))
        .any(|noun| FILES.iter().any(|file| noun.starts_with(file)))
}
