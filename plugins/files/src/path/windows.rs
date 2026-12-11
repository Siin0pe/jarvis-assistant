//! Windows' rule on a bare name: a `:` is refused, since it separates a drive
//! or names an alternate data stream, so a name holding one is a path.

/// Whether `text` is refused as a bare name here: it holds a `:`.
pub(super) fn refuses(text: &str) -> bool {
    text.contains(':')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_colon_makes_a_name_a_path() {
        assert!(refuses("C:notes.txt"));
        assert!(refuses("notes.txt:stream"));
        assert!(!refuses("notes.txt"));
    }
}
