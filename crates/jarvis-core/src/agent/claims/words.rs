//! An answer as the claim rules read it: its sentences, without what it
//! quotes, each as its words.

use crate::SentenceSplitter;

/// The sentences of `text`, lowercase, with straight apostrophes and without
/// what they quote.
pub(super) fn sentences(text: &str) -> Vec<String> {
    let text = own(text);
    let mut splitter = SentenceSplitter::new();
    let mut sentences = splitter.feed(&text);
    sentences.extend(splitter.flush());
    sentences.retain(|sentence| sentence.contains(char::is_alphabetic));
    sentences
}

/// `text`, normalized, without what it quotes.
pub(super) fn own(text: &str) -> String {
    unquoted(&normalize(text))
}

/// Whether `sentence` asks something: it then claims nothing.
pub(super) fn asks(sentence: &str) -> bool {
    sentence.trim_end_matches([')', ' ', '\n']).ends_with('?')
}

/// `text` lowercase, with straight apostrophes.
pub(super) fn normalize(text: &str) -> String {
    text.to_lowercase()
        .replace(['\u{2019}', '\u{2018}', '\u{2bc}'], "'")
}

/// The words of `text`, normalized: an apostrophe ends its word (« j' »,
/// « ai »), a hyphen joins two, and any other mark is a word of its own. The
/// colon of « 14:41 » belongs to the time.
pub(super) fn split(text: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start = None;
    let mut before = None;
    let mut chars = text.char_indices().peekable();
    while let Some((at, c)) = chars.next() {
        let next = chars.peek().map(|&(_, next)| next);
        let joins = |test: fn(char) -> bool| before.is_some_and(test) && next.is_some_and(test);
        let inside = c.is_alphanumeric()
            || (c == '-' && joins(char::is_alphanumeric))
            || (c == ':' && joins(|c| c.is_ascii_digit()));
        before = Some(c);
        if inside {
            start.get_or_insert(at);
            continue;
        }
        let end = at + c.len_utf8();
        match start.take() {
            Some(word) if c == '\'' => words.push(&text[word..end]),
            Some(word) => {
                words.push(&text[word..at]);
                if !c.is_whitespace() {
                    words.push(&text[at..end]);
                }
            }
            None if c.is_whitespace() => {}
            None => words.push(&text[at..end]),
        }
    }
    words.extend(start.map(|word| &text[word..]));
    words
}

/// Whether `word` is one of `entries`, or begins with one that ends with
/// « - ».
pub(super) fn is_one(word: &str, entries: &[&str]) -> bool {
    entries.iter().any(|entry| is(word, entry))
}

fn is(word: &str, entry: &str) -> bool {
    entry
        .strip_suffix('-')
        .map_or(word == entry, |stem| word.starts_with(stem))
}

/// What follows the one of `phrases` that `words` start with, if any.
pub(super) fn after<'a, 't>(words: &'a [&'t str], phrases: &[Vec<&str>]) -> Option<&'a [&'t str]> {
    phrases
        .iter()
        .find_map(|phrase| starts_with(words, phrase).then(|| &words[phrase.len()..]))
}

/// Whether one of `phrases` is in `words`.
pub(super) fn holds(words: &[&str], phrases: &[Vec<&str>]) -> bool {
    (0..words.len()).any(|at| after(&words[at..], phrases).is_some())
}

fn starts_with(words: &[&str], phrase: &[&str]) -> bool {
    words.len() >= phrase.len()
        && words
            .iter()
            .zip(phrase)
            .all(|(word, entry)| is(word, entry))
}

/// Whether `words`, the start of a text cut in its last word, may still go on
/// as `phrase`, or begin with it.
pub(super) fn may_start(words: &[&str], phrase: &[&str]) -> bool {
    let last = words.len().saturating_sub(1);
    words
        .iter()
        .zip(phrase)
        .enumerate()
        .all(|(at, (word, entry))| is(word, entry) || (at == last && may_become(word, entry)))
}

/// Whether `word`, cut, may still become `entry`.
pub(super) fn may_become(word: &str, entry: &str) -> bool {
    entry.trim_end_matches('-').starts_with(word)
}

/// `text`, normalized, without what it quotes, which may hold several
/// sentences. A « or “ never closed quotes the rest of the text, a " the rest
/// of its line: it may be an inch mark.
fn unquoted(text: &str) -> String {
    let mut own = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, quote, after)) = opening(rest) {
        own.push_str(before);
        rest = match (after.split_once(quote), quote) {
            (Some((quoted, after)), _) => {
                // A quoted sentence that ends also ends the one that quotes it.
                if quoted.trim_end().ends_with(['.', '!', '?', '…']) {
                    own.push('.');
                }
                after
            }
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

#[cfg(test)]
mod tests {
    use super::{sentences, split};

    #[test]
    fn a_text_is_split_into_its_words() {
        assert_eq!(
            split("j'ai mis l'e-mail à 14:41, d'accord : oui"),
            [
                "j'", "ai", "mis", "l'", "e-mail", "à", "14:41", ",", "d'", "accord", ":", "oui"
            ]
        );
    }

    #[test]
    fn what_a_text_quotes_is_not_its_own() {
        assert_eq!(
            sentences("Paul écrit : « J’annule. Je viens. » C'est tout."),
            ["paul écrit : .", "c'est tout."]
        );
        assert_eq!(sentences("“Je l'annule."), [] as [String; 0]);
    }
}
