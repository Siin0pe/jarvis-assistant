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

/// `text` without what it quotes: « le rappel « Pain » est bien programmé »
/// says it all the same. It ends at a quote whose end is not sure: what
/// follows may still be the file's.
pub(super) fn unquoted(text: &str) -> String {
    let mut own = String::new();
    let mut rest = text;
    while let Some((at, open)) = rest.char_indices().find(|(_, c)| "«“\">".contains(*c)) {
        own.push_str(&rest[..at]);
        let close = match open {
            '«' => '»',
            '“' => '”',
            // An odd one is no quote (« 24" »): nothing tells which.
            '"' if rest.matches('"').count() % 2 == 0 => '"',
            // Or a line quoted in Markdown.
            _ => return own,
        };
        let quoted = &rest[at + open.len_utf8()..];
        match quoted.split_once(close) {
            Some((inside, after)) if !inside.contains(open) => rest = after,
            _ => return own,
        }
    }
    own + rest
}

/// Whether `text` opens with a determiner, then a file.
fn opens_with_a_file(text: &str) -> bool {
    DETERMINERS
        .iter()
        .filter_map(|determiner| text.strip_prefix(determiner))
        .any(|noun| FILES.iter().any(|file| noun.starts_with(file)))
}
