//! Roman numerals in their canonical form: « XIV », never « IIII » nor
//! « IC ». A word that only looks like one (« MIX », « DIV ») is still
//! read as a numeral here; the context rules of the parent decide.

/// The value of each numeral, largest first, with the subtractive pairs.
const NUMERALS: [(u64, &str); 13] = [
    (1000, "M"),
    (900, "CM"),
    (500, "D"),
    (400, "CD"),
    (100, "C"),
    (90, "XC"),
    (50, "L"),
    (40, "XL"),
    (10, "X"),
    (9, "IX"),
    (5, "V"),
    (4, "IV"),
    (1, "I"),
];

/// The value of `text` when it is a canonical upper-case Roman numeral
/// from 1 to 3999: the numeral `value` writes back gives `text` again.
pub(super) fn value(text: &str) -> Option<u64> {
    if text.is_empty() || text.len() > 15 {
        return None;
    }
    let mut rest = text;
    let mut total = 0;
    for (value, numeral) in NUMERALS {
        while let Some(after) = rest.strip_prefix(numeral) {
            total += value;
            rest = after;
        }
    }
    (rest.is_empty() && (1..4000).contains(&total) && written(total) == text).then_some(total)
}

/// `n` written in Roman numerals.
fn written(mut n: u64) -> String {
    let mut text = String::new();
    for (value, numeral) in NUMERALS {
        while n >= value {
            text.push_str(numeral);
            n -= value;
        }
    }
    text
}
