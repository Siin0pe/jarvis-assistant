//! The cleaning of a name a server gives an object for the permission card:
//! no control or reordering character, and none when nothing visible is left
//! (ADR-0112, ADR-0145).

use jarvis_protocol::connection::{is_invisible, reorders_text};

/// `raw` on one line and without reordering characters, trimmed, or `None`
/// when it holds no visible character.
pub(crate) fn cleaned(raw: &str) -> Option<String> {
    let cleaned: String = raw
        .chars()
        .map(|ch| {
            if ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}') || reorders_text(ch) {
                ' '
            } else {
                ch
            }
        })
        .collect();
    let trimmed = cleaned.trim();
    // Braille Pattern Blank (U+2800) is drawn empty even though Unicode does
    // not classify it as Default_Ignorable.
    let visible = |ch: char| !ch.is_whitespace() && !is_invisible(ch) && ch != '\u{2800}';
    trimmed.chars().any(visible).then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use super::cleaned;

    #[test]
    fn a_name_is_one_visible_line() {
        assert_eq!(
            cleaned("Frais\u{202e}2026\u{2028}bis").as_deref(),
            Some("Frais 2026 bis")
        );
        assert_eq!(cleaned("Contrat.pdf").as_deref(), Some("Contrat.pdf"));
        assert_eq!(
            cleaned("Budget\u{200b}2026.pdf").as_deref(),
            Some("Budget\u{200b}2026.pdf")
        );
        for invisible in [
            "",
            " \n ",
            "\u{200b}",
            "\u{200d}\u{fe0f}",
            "\u{3164}",
            "\u{2800}",
            " \u{200b} \u{2800}\u{00a0}\u{3164} \u{200d}\u{fe0f} ",
        ] {
            assert_eq!(cleaned(invisible), None, "{invisible:?}");
        }
    }
}
