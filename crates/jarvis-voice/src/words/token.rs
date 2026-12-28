//! The pieces of a text before its numbers are spelled.

use jarvis_protocol::Lang;

use super::number::read_number;

#[derive(Debug, PartialEq)]
pub(super) enum Token {
    Word(String),
    /// Digits of the integer part, and of the decimal part if any.
    Number {
        int: String,
        frac: Option<String>,
    },
    Percent,
}

pub(super) fn tokenize(text: &str, lang: Lang) -> Vec<Token> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            let (int, frac, next) = read_number(&chars, i, lang);
            tokens.push(Token::Number { int, frac });
            i = next;
        } else if c.is_alphanumeric() {
            let start = i;
            while i < chars.len() && chars[i].is_alphanumeric() && !chars[i].is_ascii_digit() {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            tokens.push(Token::Word(word.to_lowercase()));
        } else {
            if c == '%' {
                tokens.push(Token::Percent);
            }
            i += 1;
        }
    }
    tokens
}

pub(super) fn split_words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split([' ', '-'])
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
}
