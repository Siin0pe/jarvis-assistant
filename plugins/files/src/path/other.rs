//! The other systems' rule on a bare name: a `:` is an ordinary character.

/// Whether `text` is refused as a bare name here: never for a `:`.
pub(super) const fn refuses(_text: &str) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colon_is_an_ordinary_character() {
        assert!(!refuses("notes.txt:stream"));
    }
}
