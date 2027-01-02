//! French numbers as speech recognition writes them: thousands grouped by a
//! dot, a decimal comma and « virgule ».

use num2words::Num2Words;

use super::digit::{digits_at, is_group_space};

/// Reads a number from `chars[i]`, French separators.
pub(super) fn read_number(chars: &[char], mut i: usize) -> (String, Option<String>, usize) {
    let (group, decimal) = ('.', ',');
    let n = digits_at(chars, i);
    let mut int: String = chars[i..i + n].iter().collect();
    i += n;
    let mut frac = None;
    while i + 1 < chars.len() {
        let sep = chars[i];
        let n = digits_at(chars, i + 1);
        if n == 0 {
            break;
        }
        if is_group_space(sep) && n == 3 {
            int.extend(&chars[i + 1..i + 4]);
            i += 4;
        } else if sep == group && n == 3 && int.len() <= 3 {
            // « 1.000 »: three digits that end the number, or are followed by
            // more groups, are thousands.
            let mut k = i;
            let mut groups = String::new();
            while k + 1 < chars.len() && chars[k] == sep && digits_at(chars, k + 1) == 3 {
                groups.extend(&chars[k + 1..k + 4]);
                k += 4;
            }
            if k < chars.len() && chars[k].is_ascii_digit() {
                break;
            }
            int.push_str(&groups);
            i = k;
        } else if sep == decimal {
            frac = Some(chars[i + 1..i + 1 + n].iter().collect());
            i += 1 + n;
            break;
        } else {
            break;
        }
    }
    (int, frac, i)
}

/// An integer spelled out; the digits themselves past `u64`.
pub(super) fn integer_words(digits: &str) -> String {
    let spelled = digits.parse::<u64>().ok().map(|n| {
        Num2Words::new(n)
            .lang(num2words::Lang::French)
            .cardinal()
            .to_words()
    });
    match spelled {
        Some(Ok(words)) => words,
        // A copy: the words returned are owned.
        _ => digits.to_owned(),
    }
}

/// A decimal spelled out: « 3,05 » is « trois virgule zéro cinq ».
pub(super) fn decimal_words(int: &str, frac: &str) -> String {
    let mut spelled = integer_words(int);
    spelled.push_str(" virgule");
    let zeros = frac.chars().take_while(|&c| c == '0').count();
    for _ in 0..zeros {
        spelled.push_str(" zéro");
    }
    if zeros < frac.len() {
        spelled.push(' ');
        spelled.push_str(&integer_words(&frac[zeros..]));
    }
    spelled
}

/// A percent sign said in French.
pub(super) const fn percent_word() -> &'static str {
    "pour cent"
}
