//! Names as they are heard, shared by the shell, files and system plugins.

#![forbid(unsafe_code)]

use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

/// `name` as it is heard: lower case, no accent however it is written
/// (macOS and some archives keep it apart from its letter), « œ » as « oe »,
/// and one space for any run of spaces, hyphens and underscores, which
/// speech does not tell apart (`Jarvis assistant` for `jarvis-assistant`).
#[must_use]
pub fn spoken(name: &str) -> String {
    let bare = name
        .nfd()
        .filter(|letter| !is_combining_mark(*letter))
        .collect::<String>()
        .to_lowercase()
        .replace('œ', "oe")
        .replace('æ', "ae");
    bare.split(|letter: char| letter.is_whitespace() || matches!(letter, '-' | '_'))
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::spoken;

    #[test]
    fn accents_and_case_are_heard_as_their_letter() {
        assert_eq!(spoken("Été"), "ete");
        assert_eq!(spoken("E\u{301}tude"), "etude");
        assert_eq!(spoken("ŒUVRE"), "oeuvre");
    }

    #[test]
    fn ligatures_are_spelled_out() {
        assert_eq!(spoken("Cœur"), "coeur");
        assert_eq!(spoken("Æther"), "aether");
    }

    #[test]
    fn spaces_hyphens_and_underscores_are_one_space() {
        assert_eq!(spoken("Jarvis-assistant"), "jarvis assistant");
        assert_eq!(spoken("mes_notes  du soir"), "mes notes du soir");
        assert_eq!(spoken("  -  "), "");
    }
}
