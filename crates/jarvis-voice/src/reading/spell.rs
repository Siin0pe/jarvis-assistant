//! Numbers spelled out in French or English: cardinals, ordinals and years,
//! by [`num2words`], with the forms a voice reads.
//!
//! `num2words` 1.2 writes the British « two hundred and five », and in
//! French appends « ième » to the last word as written, which gives
//! « cinqième », « neufième », « quatre-vingtsième »; both are put right
//! here. A number past `u64` keeps its digits: `num2words` would spell it
//! rounded, with no error.

use jarvis_protocol::Lang;
use num2words::Num2Words;

/// The gender a French number agrees with: « une heure », « vingt et une
/// pages ». English numbers have none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Gender {
    Masculine,
    Feminine,
}

/// French ordinals as `num2words` writes them, and as they are read.
const FRENCH_ORDINALS: [(&str, &str); 4] = [
    ("cinqième", "cinquième"),
    ("neufième", "neuvième"),
    ("vingtsième", "vingtième"),
    ("centsième", "centième"),
];

/// `n` in words, built by `build` from a `num2words` builder in `lang`.
fn words(n: u64, lang: Lang, build: impl FnOnce(Num2Words) -> Num2Words) -> String {
    let language = match lang {
        Lang::Fr => num2words::Lang::French,
        Lang::En => num2words::Lang::English,
    };
    match build(Num2Words::new(n).lang(language)).to_words() {
        Ok(words) if matches!(lang, Lang::En) => words
            .split(' ')
            .filter(|word| *word != "and")
            .collect::<Vec<_>>()
            .join(" "),
        Ok(words) => words,
        Err(_cannot_spell) => n.to_string(),
    }
}

/// `n` as a cardinal: « vingt et une » before a feminine noun.
pub(super) fn cardinal(n: u64, lang: Lang, gender: Gender) -> String {
    words(n, lang, |number| match gender {
        Gender::Feminine => number.prefer("feminine"),
        Gender::Masculine => number,
    })
}

/// `n` as an ordinal: « dix-neuvième », « twenty-first ».
pub(super) fn ordinal(n: u64, lang: Lang) -> String {
    let spelled = words(n, lang, Num2Words::ordinal);
    if matches!(lang, Lang::Fr) {
        for (written, read) in FRENCH_ORDINALS {
            if let Some(stem) = spelled.strip_suffix(written) {
                return format!("{stem}{read}");
            }
        }
    }
    spelled
}

/// `n` as a year: « nineteen ninety » in English, the cardinal in French.
pub(super) fn year(n: u64, lang: Lang) -> String {
    words(n, lang, Num2Words::year)
}

/// A whole number written in `digits`: each leading zero said
/// (« 06 » is « zéro six »), and the digits themselves past `u64`.
pub(super) fn digits(digits: &str, lang: Lang, gender: Gender) -> String {
    let rest = digits.trim_start_matches('0');
    let zero = match lang {
        Lang::Fr => "zéro",
        Lang::En => "zero",
    };
    let mut said = vec![zero.to_owned(); digits.len() - rest.len()];
    if !rest.is_empty() {
        said.push(
            rest.parse::<u64>()
                .map_or_else(|_past_u64| rest.to_owned(), |n| cardinal(n, lang, gender)),
        );
    }
    said.join(" ")
}

/// A phone number or a long reference, read by pairs: « zéro six, douze ».
/// An odd length leaves one digit alone after the first pair, as in
/// « +33 6 12 34 56 78 ».
pub(super) fn pairs(run: &str, lang: Lang) -> String {
    let odd = run.len() % 2 == 1;
    let mut said = Vec::with_capacity(run.len().div_ceil(2));
    let mut rest = run;
    while !rest.is_empty() {
        let len = if odd && said.len() == 1 { 1 } else { 2 };
        let (pair, tail) = rest.split_at(len.min(rest.len()));
        said.push(digits(pair, lang, Gender::Masculine));
        rest = tail;
    }
    said.join(", ")
}
