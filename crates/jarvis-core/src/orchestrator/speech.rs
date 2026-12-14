//! What the voice says of a sentence: its text without the Markdown. The
//! HUD shows the answer as written; the voice never reads « astérisque »,
//! a link's address or a code block (EF-04), nor a tool's name or a call
//! the model wrote as text instead of making it. A plugin's tool is said
//! by its label, as the card shows it.
//!
//! Each sentence is parsed with `pulldown-cmark`, the CommonMark parser
//! rustdoc uses. Only what spans several sentences is tracked here: a code
//! fence, a written call, and emphasis opened in one sentence and closed in
//! the next.

use std::sync::Arc;

use jarvis_protocol::{CORE_TOOLS, Lang};
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};

use crate::plugins_tool::SpokenTool;

/// Opens and closes a call written as text, in the chat template's syntax.
const CALL_OPEN: &str = "<tool_call>";
const CALL_CLOSE: &str = "</tool_call>";

/// The marks of a call written on one line: a function tag, or the JSON of
/// a call.
const CALL_MARKS: [&str; 3] = ["<function=", "\"arguments\":", "\"arguments\" :"];

/// Turns the sentences of one answer into text to speak.
#[derive(Debug)]
pub(super) struct SpeechFilter {
    /// Inside a fenced code block: nothing is spoken until it closes.
    in_code: bool,
    /// Inside a call written as text: nothing is spoken until it closes.
    in_call: bool,
    /// The plugins' tools; the core's are always known.
    tools: Arc<[SpokenTool]>,
    /// The language a tool's label is said in.
    lang: Lang,
}

/// A filter that knows the core's tools alone: having no label, they are
/// never said, so no language is needed.
impl Default for SpeechFilter {
    fn default() -> Self {
        Self::new(Arc::from([]), Lang::Fr)
    }
}

impl SpeechFilter {
    /// A filter that also knows the plugins' `tools`, said in `lang`.
    pub(super) fn new(tools: Arc<[SpokenTool]>, lang: Lang) -> Self {
        Self {
            in_code: false,
            in_call: false,
            tools,
            lang,
        }
    }

    /// The text to speak for `sentence`, or `None` when nothing is left to
    /// say (a code line, a fence, a rule like `---`), when it writes a call,
    /// or when it names a tool with no label: a sentence cut of its tool's
    /// name would mean nothing. A plugin's tool with a label is said by its
    /// label, never by its name.
    pub(super) fn speakable(&mut self, sentence: &str) -> Option<String> {
        let line = sentence.trim();
        if line.starts_with("```") || line.starts_with("~~~") {
            self.in_code = !self.in_code;
            return None;
        }
        if self.in_code {
            return None;
        }
        if self.in_call || line.contains(CALL_OPEN) {
            self.in_call = match (line.rfind(CALL_OPEN), line.rfind(CALL_CLOSE)) {
                (Some(open), Some(close)) => open > close,
                (Some(_), None) => true,
                (None, close) => close.is_none(),
            };
            return None;
        }
        if CALL_MARKS.iter().any(|mark| line.contains(mark)) {
            return None;
        }
        let line = self.tools_said(line)?;
        let mut text = plain_text(&line);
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

impl SpeechFilter {
    /// `line` with each plugin's tool it names said by its label, in
    /// quotes; `None` when it names a tool with no label, a core tool among
    /// them. A name is a tool's only when it holds a `.` or a `_`, as every
    /// tool's does: a plain word is speech.
    fn tools_said(&self, line: &str) -> Option<String> {
        let is_name = |name: &&str| name.contains(['.', '_']);
        if CORE_TOOLS
            .into_iter()
            .filter(is_name)
            .any(|name| mentions(line, name).next().is_some())
        {
            return None;
        }
        let mut said = line.to_owned();
        for tool in self
            .tools
            .iter()
            .filter(|tool| is_name(&tool.name.as_str()))
        {
            if mentions(&said, &tool.name).next().is_none() {
                continue;
            }
            let label = tool.label.as_ref()?;
            let quoted = match self.lang {
                Lang::Fr => format!("« {} »", label.fr),
                Lang::En => format!("\"{}\"", label.en),
            };
            let mut out = String::with_capacity(said.len() + quoted.len());
            let mut done = 0;
            for start in mentions(&said, &tool.name) {
                out.push_str(&said[done..start]);
                out.push_str(&quoted);
                done = start + tool.name.len();
            }
            out.push_str(&said[done..]);
            said = out;
        }
        Some(said)
    }
}

/// Where `line` holds `name` as a word of its own: `ui.show.` at the end of
/// a sentence, but not `menu.show` nor `ui.shows`.
fn mentions<'a>(line: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    let joined = |c: char| c.is_alphanumeric() || c == '_';
    line.match_indices(name).filter_map(move |(at, _)| {
        let before = line[..at].chars().next_back();
        let mut after = line[at + name.len()..].chars();
        let next = after.next();
        (!before.is_some_and(|c| joined(c) || c == '.')
            && !next.is_some_and(|c| joined(c) || (c == '.' && after.next().is_some_and(joined))))
        .then_some(at)
    })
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
    use jarvis_protocol::ToolLabel;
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
    fn a_sentence_that_names_a_core_tool_is_not_said() {
        assert_eq!(
            spoken(&[
                "Vérifier les paramètres du modèle via ui.show avec la vue réglages.",
                "Appelle `settings.get` pour voir.",
                "Je peux lire une compétence avec load_skill.",
                "Les réglages sont prêts.",
            ]),
            ["Les réglages sont prêts."]
        );
    }

    /// A plugin's tool, with its label when `labelled`.
    fn tool(name: &str, labelled: bool) -> SpokenTool {
        SpokenTool {
            name: name.to_owned(),
            label: labelled.then(|| ToolLabel {
                en: "Replace the selected text".to_owned(),
                fr: "Remplacer le texte sélectionné".to_owned(),
            }),
        }
    }

    #[test]
    fn a_sentence_that_names_a_plugins_tool_without_a_label_is_not_said() {
        let mut filter = SpeechFilter::new(Arc::from([tool("mail.sort", false)]), Lang::Fr);
        assert_eq!(filter.speakable("Je lance mail.sort sur ta boîte."), None);
        assert_eq!(
            filter.speakable("Ta boîte est triée."),
            Some("Ta boîte est triée.".to_owned())
        );
        // Without the plugin, the name is unknown and said as written.
        assert_eq!(
            SpeechFilter::default().speakable("Je lance mail.sort."),
            Some("Je lance mail.sort.".to_owned())
        );
    }

    #[test]
    fn a_plugins_tool_is_said_by_its_label_never_by_its_name() {
        let tools: Arc<[SpokenTool]> = Arc::from([tool("writing.replace_selection", true)]);
        let mut french = SpeechFilter::new(Arc::clone(&tools), Lang::Fr);
        assert_eq!(
            french
                .speakable(
                    "Je ne peux pas le faire avec la fonction `writing.replace_selection` \
                     sans le texte exact."
                )
                .as_deref(),
            Some(
                "Je ne peux pas le faire avec la fonction « Remplacer le texte sélectionné » \
                 sans le texte exact."
            )
        );
        let mut english = SpeechFilter::new(tools, Lang::En);
        assert_eq!(
            english
                .speakable("writing.replace_selection needs your answer.")
                .as_deref(),
            Some("\"Replace the selected text\" needs your answer.")
        );
    }

    #[test]
    fn a_tool_name_inside_another_word_is_still_said() {
        assert_eq!(
            spoken(&[
                "Le fichier menu.show est là.",
                "Il y a ui.shows et xui.show.",
                "Ouvre jarvis.fr ou rapport.docx.",
            ]),
            [
                "Le fichier menu.show est là.",
                "Il y a ui.shows et xui.show.",
                "Ouvre jarvis.fr ou rapport.docx.",
            ]
        );
    }

    #[test]
    fn a_call_written_as_text_is_not_said() {
        assert_eq!(
            spoken(&[
                "<tool_call>",
                "{\"name\": \"plugins.list\", \"arguments\": {}}",
                "</tool_call>",
                "<function=files.read> <parameter=path>a.txt</parameter> </function>",
                "{\"name\": \"weather\", \"arguments\": {\"city\": \"Lyon\"}}",
                "Voilà.",
            ]),
            ["Voilà."]
        );
        assert_eq!(
            spoken(&["<tool_call>{\"name\": \"x\"}</tool_call>", "Fini."]),
            ["Fini."]
        );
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
        fn a_tools_name_is_never_said(
            before in "[a-zA-Zé ,`*]{0,20}",
            after in "[a-zA-Zé ,`*.]{0,20}",
            labelled in any::<bool>(),
            lang in select(vec![Lang::Fr, Lang::En]),
        ) {
            let name = "writing.replace_selection";
            let mut filter = SpeechFilter::new(Arc::from([tool(name, labelled)]), lang);
            let line = format!("{before} {name} {after}");
            if let Some(said) = filter.speakable(&line) {
                prop_assert!(!said.contains("replace_selection"), "{:?}", said);
            }
        }

        #[test]
        fn any_text_gives_clean_words_or_nothing(
            sentences in prop::collection::vec(any::<String>(), 0..6),
        ) {
            let sentences: Vec<&str> = sentences.iter().map(String::as_str).collect();
            for text in spoken(&sentences) {
                prop_assert!(text.chars().any(char::is_alphanumeric), "{:?}", text);
                prop_assert!(!text.contains(['*', '`']), "{:?}", text);
                prop_assert_eq!(text.split_whitespace().collect::<Vec<_>>().join(" "), text.as_str());
            }
        }
    }
}
