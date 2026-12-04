//! What the voice says of a sentence: its text without the Markdown. The
//! HUD shows the answer as written; the voice never reads « astérisque »,
//! a link's address or a code block (JAR-45 note, EF-04).
//!
//! Each sentence is parsed with `pulldown-cmark`, the CommonMark parser
//! rustdoc uses. Only what spans several sentences is tracked here: a code
//! fence, and emphasis opened in one sentence and closed in the next.

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};

/// Turns the sentences of one answer into text to speak.
#[derive(Debug, Default)]
pub(super) struct SpeechFilter {
    /// Inside a fenced code block: nothing is spoken until it closes.
    in_code: bool,
}

impl SpeechFilter {
    /// The text to speak for `sentence`, or `None` when nothing is left to
    /// say (a code line, a fence, a rule like `---`).
    pub(super) fn speakable(&mut self, sentence: &str) -> Option<String> {
        let line = sentence.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            self.in_code = !self.in_code;
            return None;
        }
        if self.in_code {
            return None;
        }
        let mut text = plain_text(line);
        // Marks of emphasis that spans sentences stay unparsed in each one.
        text.retain(|c| !matches!(c, '*' | '`'));
        // Decoration only: nothing to say.
        if !text.chars().any(char::is_alphanumeric) {
            return None;
        }
        // One space between words, where a removed part left two.
        Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

/// The text of a line of Markdown: what a reader hears, without marks,
/// addresses, images or HTML.
fn plain_text(line: &str) -> String {
    let options = Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TABLES;
    let mut text = String::with_capacity(line.len());
    // One entry per open tag: whether its content is left unspoken.
    let mut hidden = Vec::new();
    for event in Parser::new_ext(line, options) {
        match event {
            Event::Start(tag) => hidden.push(is_unspoken(&tag)),
            Event::End(_) => {
                hidden.pop();
            }
            Event::Text(part) | Event::Code(part) if !hidden.contains(&true) => {
                text.push_str(&part);
            }
            Event::SoftBreak | Event::HardBreak => text.push(' '),
            _ => {}
        }
    }
    text
}

/// Content read silently: an image, a code block, a bare address.
fn is_unspoken(tag: &Tag<'_>) -> bool {
    matches!(
        tag,
        Tag::Image { .. }
            | Tag::CodeBlock(_)
            | Tag::HtmlBlock
            | Tag::Link {
                link_type: LinkType::Autolink | LinkType::Email,
                ..
            }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spoken(sentences: &[&str]) -> Vec<String> {
        let mut filter = SpeechFilter::default();
        sentences
            .iter()
            .filter_map(|sentence| filter.speakable(sentence))
            .collect()
    }

    #[test]
    fn removes_markdown_marks() {
        assert_eq!(
            spoken(&[
                "## Résumé",
                "Le fichier **rapport.docx** est *prêt*.",
                "- le `budget`",
                "Voir [la doc](https://jarvis.fr/doc).",
                "> C'est _urgent_ et ~~faux~~ vrai.",
            ]),
            [
                "Résumé",
                "Le fichier rapport.docx est prêt.",
                "le budget",
                "Voir la doc.",
                "C'est urgent et faux vrai.",
            ]
        );
    }

    #[test]
    fn says_nothing_of_images_addresses_and_html() {
        assert_eq!(
            spoken(&[
                "![logo](logo.png) Le logo.",
                "Écris à <support@jarvis.fr> ou va sur <https://jarvis.fr>.",
                "Une <b>vraie</b> phrase.",
            ]),
            ["Le logo.", "Écris à ou va sur .", "Une vraie phrase."]
        );
    }

    #[test]
    fn skips_code_blocks_rules_and_empty_lines() {
        assert_eq!(
            spoken(&[
                "Voici le code :",
                "```rust",
                "let x = 1;",
                "```",
                "Fin.",
                "---"
            ]),
            ["Voici le code :", "Fin."]
        );
        assert_eq!(spoken(&["**", "  ", "| --- |"]), Vec::<String>::new());
    }

    #[test]
    fn emphasis_across_sentences_is_not_read() {
        assert_eq!(
            spoken(&["**Attention.", "Ne supprime rien.**"]),
            ["Attention.", "Ne supprime rien."]
        );
    }

    #[test]
    fn keeps_plain_text_escapes_and_underscores_in_names() {
        assert_eq!(
            spoken(&["Ouvre mon_fichier.txt, c'est tout.", r"Le prix est 3 \* 2."]),
            ["Ouvre mon_fichier.txt, c'est tout.", "Le prix est 3 2."]
        );
    }

    #[test]
    fn a_line_break_is_a_space() {
        assert_eq!(
            spoken(&["Un\ndeux.", "Trois  \nquatre."]),
            ["Un deux.", "Trois quatre."]
        );
    }
}
