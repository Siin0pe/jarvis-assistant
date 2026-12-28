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

/// `text`, normalized, without what it quotes, which may hold several
/// sentences. A « or “ never closed quotes the rest of the text, a " the rest
/// of its line: it may be an inch mark.
pub(super) fn unquoted(text: &str) -> String {
    let mut own = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, quote, after)) = opening(rest) {
        own.push_str(before);
        rest = match (after.split_once(quote), quote) {
            (Some((_quoted, after)), _) => after,
            (None, '"') => after.find('\n').map_or("", |end| &after[end..]),
            (None, _) => "",
        };
    }
    own.push_str(rest);
    own
}

/// What comes before the first quote of `text`, the mark that closes it, and
/// what follows its opening.
fn opening(text: &str) -> Option<(&str, char, &str)> {
    let (at, open) = text
        .char_indices()
        .find(|(_at, c)| matches!(c, '«' | '"' | '“'))?;
    let close = match open {
        '«' => '»',
        '“' => '”',
        _ => open,
    };
    Some((&text[..at], close, &text[at + open.len_utf8()..]))
}

/// `sentence`, normalized, without its « j'ai ouvert » when a file follows it:
/// « j'ai ouvert Spotify » stays.
pub(super) fn own_words(sentence: &str) -> String {
    let mut own = sentence.to_owned();
    for opened in OPENED {
        if let Some((before, after)) = sentence.split_once(opened)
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
