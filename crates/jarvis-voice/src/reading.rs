//! What the voice reads of a sentence: numbers, dates, times, units and
//! Roman numerals written out in words, in French or English, so a voice
//! that reads letters only never skips « XIV » or « 14h30 ». The HUD shows
//! the sentence as written; the voice and the echo filter get this text.
//!
//! The numbers are spelled by `num2words` (`spell`); the rules here read
//! the context a written number needs: a Roman numeral after a sovereign's
//! name (« Louis XIV »), a keyword (« chapitre IV ») or before « siècle »,
//! an ordinal suffix (`XXe`, « 1er », « 21st »), a time (« 14h30 »,
//! « 2:30 pm »), a date (« 13/12/2026 », « 2026-12-13 »), a unit
//! (« 12,5 km », « 30 % », « 12,50 € »), a phone number written in one run
//! (« 0612345678 », « +33612345678 »). A capital letter that only looks
//! like a numeral (« Le », « type C », « Washington DC ») stays a word.

mod calendar;
mod pieces;
mod roman;
mod spell;
mod units;

use jarvis_protocol::Lang;

use self::calendar::{MONTHS_EN, date, time};
use self::pieces::{Number, Piece, gap, listed, mark, number, pieces, word, word_before};
use self::spell::{Gender, cardinal, digits, ordinal, pairs, year};
use self::units::Unit;
use crate::words::decimal_words;

/// Words after which a Roman numeral is a plain number: « chapitre IV »,
/// « World War II ».
const NUMBERED: &[&str] = &[
    "chapitre", "tome", "acte", "livre", "partie", "titre", "scène", "annexe", "leçon", "saison",
    "épisode", "niveau", "classe", "chant", "étape", "volume", "section", "article", "phase",
    "type", "chapter", "part", "book", "act", "scene", "appendix", "season", "episode", "level",
    "class", "war", "title", "stage", "step",
];

/// Words before which a Roman numeral is an ordinal: « XX siècle ».
const CENTURY: &[&str] = &[
    "siècle",
    "siècles",
    "millénaire",
    "millénaires",
    "century",
    "centuries",
    "millennium",
];

/// English words after which four digits are a year: « in 1990 ».
const BEFORE_YEAR: &[&str] = &[
    "in", "since", "from", "until", "till", "by", "of", "year", "around", "circa", "before",
    "after", "during",
];

/// French feminine nouns a number often counts: « une heure », « vingt et
/// une pages ».
const FEMININE: &[&str] = &[
    "heure",
    "heures",
    "minute",
    "minutes",
    "seconde",
    "secondes",
    "fois",
    "semaine",
    "semaines",
    "année",
    "années",
    "personne",
    "personnes",
    "page",
    "pages",
    "étape",
    "étapes",
    "chose",
    "choses",
    "tâche",
    "tâches",
    "fenêtre",
    "fenêtres",
    "ligne",
    "lignes",
    "note",
    "notes",
    "question",
    "questions",
    "nuit",
    "alarme",
    "alarmes",
    "journée",
    "journées",
    "réunion",
    "réunions",
    "réponse",
    "réponses",
    "photo",
    "photos",
    "chanson",
    "chansons",
    "recette",
    "recettes",
    "tasse",
    "tasses",
    "cuillère",
    "cuillères",
];

/// First names a reigning I, V or X follows, French and English: after
/// another capital word, a lone letter stays a letter (« Monsieur X »).
const REGNAL: &[&str] = &[
    "abdallah",
    "abdullah",
    "adrian",
    "adrien",
    "albert",
    "alexander",
    "alexandre",
    "alfonso",
    "alphonse",
    "amenhotep",
    "aménophis",
    "anne",
    "baudouin",
    "benedict",
    "benoît",
    "boniface",
    "calixte",
    "callixtus",
    "carl",
    "carlos",
    "carol",
    "catherine",
    "celestine",
    "charles",
    "christian",
    "christine",
    "clement",
    "clément",
    "constantin",
    "constantine",
    "célestin",
    "edouard",
    "edward",
    "elisabeth",
    "elizabeth",
    "emmanuel",
    "felipe",
    "ferdinand",
    "francis",
    "françois",
    "frederick",
    "frederik",
    "friedrich",
    "frédéric",
    "george",
    "georges",
    "gregory",
    "grégoire",
    "guillaume",
    "gustaf",
    "gustav",
    "gustave",
    "haakon",
    "hadrien",
    "harald",
    "hassan",
    "henri",
    "henry",
    "honorius",
    "innocent",
    "isabella",
    "isabelle",
    "ivan",
    "jacques",
    "james",
    "jean",
    "jeanne",
    "john",
    "joseph",
    "jules",
    "julius",
    "karl",
    "leo",
    "leopold",
    "louis",
    "léon",
    "léopold",
    "marie",
    "martin",
    "mary",
    "mohamed",
    "mohammed",
    "muhammad",
    "napoleon",
    "napoléon",
    "nicholas",
    "nicolas",
    "olaf",
    "olav",
    "otto",
    "paul",
    "pedro",
    "peter",
    "philip",
    "philippe",
    "pie",
    "pierre",
    "pius",
    "ptolemy",
    "ptolémée",
    "rama",
    "ramses",
    "ramsès",
    "richard",
    "robert",
    "selim",
    "sixte",
    "sixtus",
    "stephen",
    "urbain",
    "urban",
    "victor",
    "wilhelm",
    "william",
    "édouard",
    "élisabeth",
    "étienne",
];

/// The fewest digits of a run that starts with 0 or « + » and is read as a
/// phone number or a reference, not as an amount.
const PHONE_DIGITS: usize = 9;

/// `text` as the voice reads it in `lang`.
pub(crate) fn spoken(text: &str, lang: Lang) -> String {
    let pieces = pieces(text, lang);
    let mut out = String::with_capacity(text.len() + text.len() / 2);
    let mut i = 0;
    while i < pieces.len() {
        if let Some((said, next)) = read(&pieces, i, lang) {
            join(&mut out, &said);
            i = next;
        } else {
            let start = out.len();
            pieces[i].write(&mut out);
            // A word written against a number read out: « 4K ».
            if out[..start].ends_with(char::is_alphanumeric)
                && out[start..].starts_with(char::is_alphanumeric)
            {
                out.insert(start, ' ');
            }
            i += 1;
        }
    }
    out
}

/// Appends `said`, a space before it when it would touch a word.
fn join(out: &mut String, said: &str) {
    if out.ends_with(char::is_alphanumeric) && said.starts_with(char::is_alphanumeric) {
        out.push(' ');
    }
    out.push_str(said);
}

/// What the pieces from `i` read as, and the index past them; `None` keeps
/// the piece as written.
fn read(p: &[Piece], i: usize, lang: Lang) -> Option<(String, usize)> {
    match &p[i] {
        Piece::Number(number) => Some(number_at(p, i, number, lang)),
        Piece::Word(word) => word_at(p, i, word, lang),
        Piece::Mark(mark) => mark_at(p, i, *mark, lang),
        Piece::Space(_) => None,
    }
}

/// A number, with what follows it.
fn number_at(p: &[Piece], i: usize, n: &Number, lang: Lang) -> (String, usize) {
    date(p, i, lang)
        .or_else(|| time(p, i, lang))
        .or_else(|| {
            let said = ordinal_word(n.whole()?, word(p, i + 1)?, lang)?;
            Some((said, i + 2))
        })
        .or_else(|| decade(p, i, n, lang))
        .or_else(|| {
            let (unit, next) = unit_after(p, gap(p, i + 1))?;
            Some((quantity(n, unit, lang), next))
        })
        .unwrap_or_else(|| (plain(p, i, n, lang), i + 1))
}

/// The ordinal `value` with its written `suffix`: « 1er », `XXe`, « 2nd ».
fn ordinal_word(value: u64, suffix: &str, lang: Lang) -> Option<String> {
    let french = matches!(lang, Lang::Fr);
    match suffix {
        "er" | "ᵉʳ" if french && value == 1 => Some("premier".to_owned()),
        "re" | "ère" | "ere" | "ʳᵉ" if french && value == 1 => Some("première".to_owned()),
        "nd" if french && value == 2 => Some("second".to_owned()),
        "nde" if french && value == 2 => Some("seconde".to_owned()),
        "es" | "èmes" | "emes" | "ᵉˢ" if french => Some(ordinal(value, lang) + "s"),
        "e" | "ème" | "eme" | "ième" | "ieme" | "è" | "ᵉ" if french => {
            Some(ordinal(value, lang))
        }
        "st" | "nd" | "rd" | "th" => Some(ordinal(value, lang)),
        _ => None,
    }
}

/// An English decade: « 1990s » is « nineteen nineties ».
fn decade(p: &[Piece], i: usize, n: &Number, lang: Lang) -> Option<(String, usize)> {
    if !matches!(lang, Lang::En) || word(p, i + 1)? != "s" {
        return None;
    }
    let value = n.plain(4)?;
    if value < 10 || value % 10 != 0 {
        return None;
    }
    let words = if (1100..2100).contains(&value) {
        year(value, lang)
    } else {
        cardinal(value, lang, Gender::Masculine)
    };
    let said = match words.strip_suffix('y') {
        Some(stem) => format!("{stem}ies"),
        None => words + "s",
    };
    Some((said, i + 2))
}

/// The unit written from `j`, and the index past it: the longest symbol of
/// one to three pieces (« km/h » before « km »).
fn unit_after(p: &[Piece], j: usize) -> Option<(&'static Unit, usize)> {
    (1..=3).rev().find_map(|len| {
        let mut symbol = String::new();
        for piece in p.get(j..j + len)? {
            match piece {
                Piece::Word(w) => symbol.push_str(w),
                Piece::Mark(c) => symbol.push(*c),
                Piece::Number(_) | Piece::Space(_) => return None,
            }
        }
        let unit = units::by_symbol(&symbol)?;
        // « 1 l'a » is no litre, « 5m2 » no metre.
        let next = p.get(j + len);
        let free = !matches!(next, Some(Piece::Mark('\'' | '’') | Piece::Number(_)));
        free.then_some((unit, j + len))
    })
}

/// `n` with its `unit`: « douze virgule cinq kilomètres », « douze euros
/// cinquante ».
fn quantity(n: &Number, unit: &Unit, lang: Lang) -> String {
    let gender = if unit.feminine && matches!(lang, Lang::Fr) {
        Gender::Feminine
    } else {
        Gender::Masculine
    };
    let int: Option<u64> = n.int.parse().ok();
    if unit.money
        && let Some(cents) = n.frac.as_deref().filter(|f| f.len() == 2)
    {
        let mut said = format!(
            "{} {}",
            digits(&n.int, lang, gender),
            unit.name(lang, plural(int, None, lang))
        );
        if let Some(cents) = cents.parse::<u64>().ok().filter(|c| *c > 0) {
            said.push(' ');
            said.push_str(&cardinal(cents, lang, Gender::Masculine));
        }
        return said;
    }
    let words = match &n.frac {
        None => digits(&n.int, lang, gender),
        Some(frac) => decimal_words(&n.int, frac, lang),
    };
    format!(
        "{words} {}",
        unit.name(lang, plural(int, n.frac.as_deref(), lang))
    )
}

/// Whether a unit after `int` (and `frac`) is plural: from 2 in French,
/// anything but exactly 1 in English.
fn plural(int: Option<u64>, frac: Option<&str>, lang: Lang) -> bool {
    match lang {
        Lang::Fr => int.is_none_or(|v| v >= 2),
        Lang::En => int != Some(1) || frac.is_some_and(|f| f.bytes().any(|b| b != b'0')),
    }
}

/// A number alone: a phone number by pairs, a year after « in » in English,
/// a feminine count before « heures » in French, else the cardinal or the
/// decimal.
fn plain(p: &[Piece], i: usize, n: &Number, lang: Lang) -> String {
    if let Some(frac) = &n.frac {
        return decimal_words(&n.int, frac, lang);
    }
    // `text`, not `int`: « +1.000.000.000 » is grouped, so it is an amount.
    if n.text.len() >= PHONE_DIGITS
        && n.text.bytes().all(|b| b.is_ascii_digit())
        && (n.text.starts_with('0') || after_plus_sign(p, i))
    {
        return pairs(&n.text, lang);
    }
    if matches!(lang, Lang::En)
        && let Some(value) = n.plain(4).filter(|v| (1000..2100).contains(v))
        && word_before(p, i).is_some_and(|w| listed(BEFORE_YEAR, w) || MONTHS_EN.contains(&w))
    {
        return year(value, lang);
    }
    let feminine =
        matches!(lang, Lang::Fr) && word(p, gap(p, i + 1)).is_some_and(|w| listed(FEMININE, w));
    let gender = if feminine {
        Gender::Feminine
    } else {
        Gender::Masculine
    };
    digits(&n.int, lang, gender)
}

/// Whether a « + » opens the number at `i`: one written against a number
/// before it is an addition.
fn after_plus_sign(p: &[Piece], i: usize) -> bool {
    i.checked_sub(1).is_some_and(|plus| {
        mark(p, plus) == Some('+')
            && plus
                .checked_sub(1)
                .is_none_or(|before| number(p, before).is_none())
    })
}

/// A mark: a minus sign or a currency written before its number.
fn mark_at(p: &[Piece], i: usize, c: char, lang: Lang) -> Option<(String, usize)> {
    match c {
        // A minus sign against a number, at the start or after a space:
        // « -5 °C », not « 2020-2026 ».
        '-' | '−'
            if number(p, i + 1).is_some()
                && (i == 0 || matches!(p[i - 1], Piece::Space(_) | Piece::Mark('('))) =>
        {
            let minus = match lang {
                Lang::Fr => "moins ",
                Lang::En => "minus ",
            };
            Some((minus.to_owned(), i + 1))
        }
        // A currency written first: « $12 », « €5 ».
        '$' | '€' | '£' => {
            let n = number(p, i + 1)?;
            let unit = units::by_symbol(c.encode_utf8(&mut [0; 4]))?;
            Some((quantity(n, unit, lang), i + 2))
        }
        _ => None,
    }
}

/// A word: « n° », a Roman numeral with its suffix or in its context.
fn word_at(p: &[Piece], i: usize, w: &str, lang: Lang) -> Option<(String, usize)> {
    if matches!(w, "n" | "N") && mark(p, i + 1) == Some('°') {
        let said = match lang {
            Lang::Fr => "numéro",
            Lang::En => "number",
        };
        return Some((said.to_owned(), i + 2));
    }
    roman_with_suffix(w, lang)
        .or_else(|| roman_in_context(p, i, w, lang))
        .map(|said| (said, i + 1))
}

/// A Roman numeral with an ordinal suffix: `XXe`, `Ier`, `IIIrd`.
/// A lone L, C, D or M is a word (« Le », « Ces », « Des »).
fn roman_with_suffix(w: &str, lang: Lang) -> Option<String> {
    let end = w.find(|c: char| !matches!(c, 'I' | 'V' | 'X' | 'L' | 'C' | 'D' | 'M'))?;
    let (numeral, suffix) = w.split_at(end);
    if numeral.is_empty() || (numeral.len() == 1 && !matches!(numeral, "I" | "V" | "X")) {
        return None;
    }
    ordinal_word(roman::value(numeral)?, suffix, lang)
}

/// A Roman numeral alone, read when its context says it is one: before
/// « siècle », after a keyword such as « chapitre », or after a name
/// (« Louis XIV », « Henry VIII »). Only I, V and X make a sovereign's
/// or a century's numeral, so « Washington DC » stays letters; a single
/// one of them follows only a reigning first name (« Charles X », not
/// « Génération X »); an English
/// « I » is a sovereign's only before a punctuation mark (« Elizabeth I. »),
/// never in « Then I went ».
fn roman_in_context(p: &[Piece], i: usize, w: &str, lang: Lang) -> Option<String> {
    let value = roman::value(w)?;
    let small = w.bytes().all(|b| matches!(b, b'I' | b'V' | b'X'));
    if small && word(p, gap(p, i + 1)).is_some_and(|next| listed(CENTURY, next)) {
        return Some(ordinal(value, lang));
    }
    let before = word_before(p, i)?;
    if listed(NUMBERED, before) && (small || w.len() > 1) {
        return Some(cardinal(value, lang, Gender::Masculine));
    }
    let named = before.chars().count() > 1
        && before.starts_with(char::is_uppercase)
        && before.chars().skip(1).all(char::is_lowercase);
    let pronoun = matches!(lang, Lang::En)
        && w == "I"
        && !matches!(
            p.get(i + 1),
            None | Some(Piece::Mark('.' | ',' | ';' | ':' | '!' | '?' | ')'))
        );
    let lettered = w.len() == 1 && !listed(REGNAL, before);
    if !small || !named || lettered || pronoun {
        return None;
    }
    Some(match lang {
        Lang::Fr if value == 1 => "premier".to_owned(),
        Lang::Fr => cardinal(value, lang, Gender::Masculine),
        Lang::En => format!("the {}", ordinal(value, lang)),
    })
}

#[cfg(test)]
mod tests;
