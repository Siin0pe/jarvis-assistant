//! The text of a hypothesis as Jarvis gives it: without the model's tags,
//! with the language a tag names. Pure text, apart from sherpa-onnx.

use jarvis_protocol::Lang;

/// Removes the model's tags (`<fr-FR>`, `<unk>`) and extra spaces, and
/// returns the language of the last language tag, French or English.
/// Nemotron can write such a tag; its sherpa-onnx 2.0.3 export measured by
/// the bench wrote none (JAR-85).
pub(super) fn clean_text(raw: &str) -> (String, Option<Lang>) {
    let mut text = String::with_capacity(raw.len());
    let mut lang = None;
    let mut rest = raw;
    while let Some(open) = rest.find('<') {
        text.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let tag_len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .unwrap_or(after.len());
        match after[tag_len..].chars().next() {
            // `<fr-FR>`, `<unk>`: a tag of the model.
            Some('>') if tag_len > 0 => {
                match after[..tag_len].split(['-', '_']).next() {
                    Some("fr") => lang = Some(Lang::Fr),
                    Some("en") => lang = Some(Lang::En),
                    _ => {}
                }
                rest = &after[tag_len + 1..];
            }
            // The start of a tag cut at the end of a partial text.
            None => {
                rest = "";
                break;
            }
            // Text, such as « 3 < 5 ».
            _ => {
                text.push('<');
                rest = after;
            }
        }
    }
    text.push_str(rest);
    (text.split_whitespace().collect::<Vec<_>>().join(" "), lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_are_removed_and_give_the_language() {
        assert_eq!(
            clean_text("<fr-FR> Mets un  minuteur."),
            ("Mets un minuteur.".to_owned(), Some(Lang::Fr))
        );
        assert_eq!(
            clean_text(" What time is it?<en-US>"),
            ("What time is it?".to_owned(), Some(Lang::En))
        );
        assert_eq!(
            clean_text("<de-DE> Guten Tag"),
            ("Guten Tag".to_owned(), None)
        );
        assert_eq!(clean_text("plain text"), ("plain text".to_owned(), None));
        // An unclosed tag is not text.
        assert_eq!(clean_text("oui <fr"), ("oui".to_owned(), None));
        // A tag that is not a language keeps the last language; a lone `<`
        // is text.
        assert_eq!(
            clean_text("<fr-FR> trois <unk> heures"),
            ("trois heures".to_owned(), Some(Lang::Fr))
        );
        assert_eq!(clean_text("3 < 5 > 2"), ("3 < 5 > 2".to_owned(), None));
    }

    #[test]
    fn a_language_tag_reads_its_language_in_lower_case_only() {
        // Nemotron writes lower-case tags; « FR » is not French.
        assert_eq!(clean_text("<FR-FR> Bonjour"), ("Bonjour".to_owned(), None));
    }

    #[test]
    fn an_underscore_separates_the_language_of_a_tag() {
        assert_eq!(
            clean_text("<en_GB> Hello"),
            ("Hello".to_owned(), Some(Lang::En))
        );
    }

    #[test]
    fn a_tag_cut_at_the_end_of_a_partial_text_is_dropped() {
        // A partial text may end in the middle of a tag: it is not spoken.
        assert_eq!(clean_text("oui <fr-FR"), ("oui".to_owned(), None));
    }

    #[test]
    fn an_empty_angle_pair_stays_text() {
        // A tag needs a name: « <> » is what the user said.
        assert_eq!(clean_text("a <> b"), ("a <> b".to_owned(), None));
    }
}
