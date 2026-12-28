//! The digits read at one place of a text.

/// Number of ASCII digits from `chars[from]`.
pub(crate) fn digits_at(chars: &[char], from: usize) -> usize {
    chars[from.min(chars.len())..]
        .iter()
        .take_while(|c| c.is_ascii_digit())
        .count()
}

/// Thin and narrow no-break spaces that group thousands (« 10 000 »).
pub(super) fn is_group_space(c: char) -> bool {
    matches!(c, '\u{a0}' | '\u{202f}' | '\u{2009}')
}
