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
        normalized(&text)
    }
}

/// The text to speak for a sentence of Jarvis's own, such as a plan's
/// announcement: it carries no Markdown, so none is interpreted and no
/// state is kept. The answer's [`SpeechFilter`] is left alone, so a code
/// block the answer opened and never closed cannot mute it (JAR-223).
pub(super) fn own_text(sentence: &str) -> Option<String> {
    normalized(sentence.trim())
}

/// The words of a line, with one space between them; `None` when it has
/// nothing a voice could read (decoration only).
fn normalized(text: &str) -> Option<String> {
    if !text.chars().any(char::is_alphanumeric) {
        return None;
    }
    // One space between words, where a removed part left two.
    Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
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
    use proptest::prelude::*;
    use proptest::sample::select;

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
    fn own_text_is_read_as_written_without_markdown_state() {
        assert_eq!(
            own_text("  Je vais supprimer a.txt.  "),
            Some("Je vais supprimer a.txt.".to_owned())
        );
        // None of it is Markdown: a fence in Jarvis's own words is just
        // text, and it toggles nothing.
        assert_eq!(
            own_text("Je vais lire ``` et ~~~."),
            Some("Je vais lire ``` et ~~~.".to_owned())
        );
        assert_eq!(own_text("  ~~~  "), None);
    }

    /// A word, with letters a voice reads.
    fn word() -> impl Strategy<Value = String> {
        "[a-zA-Zéèàç0-9]{1,8}"
    }

    /// One part of a line: its Markdown, and the word the voice says, if
    /// any.
    fn part() -> impl Strategy<Value = (String, Option<String>)> {
        let kind = select(vec![
            "plain",
            "strong",
            "em",
            "underscore",
            "both",
            "nested",
            "code",
            "strike",
            "tilde",
            "escaped",
            "link",
            "titled",
            "html",
            "image",
            "autolink",
            "email",
        ]);
        (kind, word(), "[a-z0-9]{1,8}").prop_map(|(kind, word, ascii)| {
            let (markdown, spoken) = match kind {
                "plain" => (word.clone(), true),
                "strong" => (format!("**{word}**"), true),
                "em" => (format!("*{word}*"), true),
                "underscore" => (format!("_{word}_"), true),
                "both" => (format!("***{word}***"), true),
                "nested" => (format!("**_{word}_**"), true),
                "tilde" => (format!("~{word}~"), true),
                "escaped" => (format!(r"\*{word}\*"), true),
                "titled" => (format!("[{word}](https://jarvis.fr \"{word}\")"), true),
                "code" => (format!("`{word}`"), true),
                "strike" => (format!("~~{word}~~"), true),
                "link" => (format!("[{word}](https://jarvis.fr/{word})"), true),
                "html" => (format!("<b>{word}</b>"), true),
                "image" => (format!("![{word}](https://jarvis.fr/{word}.png)"), false),
                "autolink" => (format!("<https://jarvis.fr/{word}>"), false),
                // CommonMark sees an address only in ASCII.
                _ => (format!("<{ascii}@jarvis.fr>"), false),
            };
            (markdown, spoken.then_some(word))
        })
    }

    /// A line of Markdown, and what the voice must say of it.
    fn markdown_line() -> impl Strategy<Value = (String, Option<String>)> {
        let prefix = select(vec![
            "", "# ", "### ", "- ", "* ", "+ ", "> ", "1. ", "> - ",
        ]);
        (prefix, prop::collection::vec(part(), 0..6)).prop_map(|(prefix, parts)| {
            let markdown: Vec<String> =
                parts.iter().map(|(markdown, _)| markdown.clone()).collect();
            let spoken: Vec<String> = parts.into_iter().filter_map(|(_, spoken)| spoken).collect();
            let line = format!("{prefix}{}", markdown.join(" "));
            (line, (!spoken.is_empty()).then(|| spoken.join(" ")))
        })
    }

    /// A line that does not open or close a code fence.
    fn code_line() -> impl Strategy<Value = String> {
        any::<String>().prop_filter("not a fence", |line| {
            let line = line.trim();
            !line.starts_with("```") && !line.starts_with("~~~")
        })
    }

    proptest! {
        #[test]
        fn says_the_words_of_any_markdown_and_nothing_else(
            (line, expected) in markdown_line(),
        ) {
            prop_assert_eq!(SpeechFilter::default().speakable(&line), expected, "{}", line);
        }

        #[test]
        fn says_nothing_inside_a_code_block(
            before in prop::collection::vec(markdown_line(), 0..3),
            code in prop::collection::vec(code_line(), 0..4),
            after in prop::collection::vec(markdown_line(), 0..3),
        ) {
            let mut lines: Vec<String> = before.iter().map(|(line, _)| line.clone()).collect();
            lines.push("```text".to_owned());
            lines.extend(code);
            lines.push("```".to_owned());
            lines.extend(after.iter().map(|(line, _)| line.clone()));
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            let expected: Vec<String> =
                before.into_iter().chain(after).filter_map(|(_, spoken)| spoken).collect();
            prop_assert_eq!(spoken(&lines), expected);
        }

        #[test]
        fn any_text_gives_clean_words_or_nothing(
            sentences in prop::collection::vec(any::<String>(), 0..6),
        ) {
            let sentences: Vec<&str> = sentences.iter().map(String::as_str).collect();
            for text in spoken(&sentences) {
                prop_assert!(text.chars().any(char::is_alphanumeric), "{:?}", text);
                prop_assert!(!text.contains(['*', '`']), "{:?}", text);
                prop_assert_eq!(text.split_whitespace().collect::<Vec<_>>().join(" "), text.clone());
            }
        }
    }
}
