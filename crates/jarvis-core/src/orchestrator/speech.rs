//! What the voice says of a sentence: its text without the Markdown. The
//! HUD shows the answer with its marks hidden; the voice never reads « astérisque »,
//! a link's address, an id or a code block (EF-04, `unreadable`), nor a tool's name or a call
//! the model wrote as text instead of making it. A tool is said by its
//! label (`ToolNames`), as the answer and the card show it.
//!
//! Each sentence is parsed with `pulldown-cmark`, the CommonMark parser
//! rustdoc uses. Only what spans several sentences is tracked here: a code
//! block, followed line by line as the screen follows it (`Markdown`), a
//! written call, and emphasis opened in one sentence and closed in the next.

use std::sync::Arc;

use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};

use super::markdown::Markdown;
use super::tool_names::ToolNames;
use crate::sentence::Sentence;

mod unreadable;

/// Opens and closes a call written as text, in the chat template's syntax.
const CALL_OPEN: &str = "<tool_call>";
const CALL_CLOSE: &str = "</tool_call>";

/// The marks of a call written on one line: a function tag, or the JSON of
/// a call.
const CALL_MARKS: [&str; 3] = ["<function=", "\"arguments\":", "\"arguments\" :"];

/// Turns the sentences of one answer into text to speak.
#[derive(Debug)]
pub(super) struct SpeechFilter {
    /// The lines read so far: nothing of a code block is spoken.
    lines: Markdown,
    /// Inside a call written as text: nothing is spoken until it closes.
    in_call: bool,
    /// The tools' names, and what is said in their place.
    names: Arc<ToolNames>,
}

/// A filter that knows the core's tools alone, with no label: a sentence
/// that names one is not said.
impl Default for SpeechFilter {
    fn default() -> Self {
        Self::new(Arc::new(ToolNames::core_unlabelled()))
    }
}

impl SpeechFilter {
    /// A filter that says the tools of `names` by their labels.
    pub(super) fn new(names: Arc<ToolNames>) -> Self {
        Self {
            lines: Markdown::default(),
            in_call: false,
            names,
        }
    }

    /// The text to speak for `line`, a line of its own: a line break in a
    /// value it quotes opens no block. See [`Self::said_of`].
    pub(super) fn speakable(&mut self, line: &str) -> Option<String> {
        // One line for the block reader and the Markdown parser alike: a
        // fence in the value would cut the sentence short.
        let line = line.replace(['\n', '\r'], " ");
        self.lines.break_line();
        for c in line.chars() {
            self.lines.pass(c);
        }
        self.said_of(&line)
    }

    /// The text to speak for the next sentence of an answer, which may go on
    /// with the line of the one ahead of it. See [`Self::said_of`].
    pub(super) fn speakable_next(&mut self, sentence: &Sentence) -> Option<String> {
        if sentence.breaks == 0 {
            // The splitter trimmed it: « 1. » then a fence is still one.
            self.lines.pass(' ');
        }
        // Two of them end a quoted block left open, as on screen.
        for _ in 0..sentence.breaks {
            self.lines.break_line();
        }
        for c in sentence.text.chars() {
            self.lines.pass(c);
        }
        self.said_of(&sentence.text)
    }

    /// The text to speak for `sentence`, just read into `lines`, or `None`
    /// when nothing is left to say (a code line, a fence, a rule like `---`),
    /// when it writes a call, or when it names a tool with no label: a
    /// sentence cut of its tool's name would mean nothing. A tool with a
    /// label is said by its label, never by its name.
    fn said_of(&mut self, sentence: &str) -> Option<String> {
        if self.lines.in_code() {
            return None;
        }
        let line = sentence.trim();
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
        if self.names.names_unlabelled(line) {
            return None;
        }
        let plain = plain_text(&self.names.said(line));
        // Some names stand as words only once the marks are gone (`_name_`).
        if self.names.names_unlabelled(&plain) {
            return None;
        }
        let mut text = self.names.said(&plain);
        // Marks of emphasis that spans sentences stay unparsed in each one.
        text.retain(|c| !matches!(c, '*' | '`'));
        let text = without_loose_underscores(&text);
        // A name behind such a mark stands as a word only now.
        if self.names.names_unlabelled(&text) {
            return None;
        }
        let text = unreadable::readable(&self.names.said(&text))?;
        // Whatever the removals above glued to a name, none that the sentence
        // wrote as a word is said.
        if self.names.survives(&without_escapes(line), &text) {
            return None;
        }
        // Decoration only: nothing to say.
        if !text.chars().any(char::is_alphanumeric) {
            return None;
        }
        // One space between words, where a removed part left two.
        Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }
}

/// `line` as the rule of the word reads it: without the `\` of an escape,
/// which the Markdown parser drops even inside a name, and without its loose
/// `_`. A `\` ahead of a letter or a digit is a path's, and stays. The other
/// marks of Markdown already end a word for that rule.
fn without_escapes(line: &str) -> String {
    let mut bare = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            bare.push(c);
            continue;
        }
        match chars.peek() {
            Some(next) if next.is_ascii_punctuation() => {}
            Some(next) if next.is_alphanumeric() => bare.push(c),
            _ => bare.push(' '),
        }
    }
    without_loose_underscores(&bare)
}

/// `text` without its runs of `_` that are not inside a word: a voice does
/// not say them, and one left by an emphasis would hide a tool's name.
/// `mon_fichier` stays whole.
fn without_loose_underscores(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('_') {
        let (before, run) = rest.split_at(at);
        kept.push_str(before);
        rest = run.trim_start_matches('_');
        if kept
            .trim_end_matches(unreadable::is_accent)
            .ends_with(char::is_alphanumeric)
            && rest.starts_with(char::is_alphanumeric)
        {
            kept.push_str(&run[..run.len() - rest.len()]);
        }
    }
    kept.push_str(rest);
    kept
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
    use jarvis_protocol::{Lang, ToolLabel};
    use proptest::prelude::*;
    use proptest::sample::select;

    use super::*;
    use crate::plugins_tool::SpokenTool;
    use crate::sentence::SentenceSplitter;

    /// A filter that knows `tools` beside the core's, said in `lang`.
    fn knowing(tools: &[SpokenTool], lang: Lang) -> SpeechFilter {
        SpeechFilter::new(Arc::new(ToolNames::new(tools, lang)))
    }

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

    /// What is said of `answer`, cut into sentences as a turn cuts it.
    fn spoken_answer(answer: &str) -> Vec<String> {
        let mut splitter = SentenceSplitter::new();
        let mut sentences = splitter.feed_lines(answer);
        sentences.extend(splitter.flush_lines());
        let mut filter = SpeechFilter::default();
        sentences
            .iter()
            .filter_map(|sentence| filter.speakable_next(sentence))
            .collect()
    }

    #[test]
    fn a_block_opened_on_a_list_or_quote_line_is_not_read() {
        for block in [
            ["- ```sh", "  ls -la", "  ```"],
            ["1. ```python", "   x = 1", "   ```"],
            ["> ```", "> rm -r build", "> ```"],
        ] {
            let mut lines = block.to_vec();
            lines.push("Suite.");
            assert_eq!(spoken(&lines), ["Suite."], "{block:?}");
        }
    }

    #[test]
    fn inline_code_in_three_backticks_mutes_nothing() {
        assert_eq!(
            spoken(&["```ls``` liste les fichiers.", "Suite."]),
            ["ls liste les fichiers.", "Suite."]
        );
    }

    #[test]
    fn a_quoted_list_number_cut_from_its_fence_still_opens_the_block() {
        assert_eq!(spoken_answer("> 1. ```\n> ls\n> ```\nSuite."), ["Suite."]);
    }

    #[test]
    fn code_cut_by_the_splitter_opens_and_closes_no_block() {
        assert_eq!(
            spoken_answer("Tape ```cd a. ``` puis valide.\nSuite."),
            ["Tape cd a.", "Suite."]
        );
        assert_eq!(
            spoken_answer("> ```\n> echo a. ```\n> ```\nSuite."),
            ["Suite."]
        );
    }

    #[test]
    fn a_blank_line_ends_a_quoted_block_left_open() {
        assert_eq!(spoken_answer("> ```\n> ls\n\n> Suite."), ["Suite."]);
    }

    #[test]
    fn a_line_break_in_a_whole_line_opens_no_block() {
        let announcement = "Je vais écrire « Voici :\n```\nls », je le fais ?";
        let said = SpeechFilter::default().speakable(announcement);
        assert!(
            said.as_ref()
                .is_some_and(|said| said.contains("je le fais")),
            "{said:?}"
        );
    }

    #[test]
    fn a_core_tool_is_said_by_its_label() {
        assert_eq!(
            knowing(&[], Lang::Fr)
                .speakable("Je passe par `ui.show`.")
                .as_deref(),
            Some("Je passe par « Afficher une vue ».")
        );
    }

    #[test]
    fn a_sentence_that_names_a_tool_without_a_label_is_not_said() {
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
            label: labelled.then(|| {
                ToolLabel::en_fr(
                    "Replace the selected text",
                    "Remplacer le texte sélectionné",
                )
            }),
        }
    }

    #[test]
    fn a_sentence_that_names_a_plugins_tool_without_a_label_is_not_said() {
        let mut filter = knowing(&[tool("mail.sort", false)], Lang::Fr);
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
        let tools = [tool("writing.replace_selection", true)];
        let mut french = knowing(&tools, Lang::Fr);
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
        let mut english = knowing(&tools, Lang::En);
        assert_eq!(
            english
                .speakable("writing.replace_selection needs your answer.")
                .as_deref(),
            Some("“Replace the selected text” needs your answer.")
        );
    }

    /// What a French voice that knows `writing.replace_selection` says of
    /// `sentence`.
    fn said_with_the_label(sentence: &str) -> Option<String> {
        knowing(&[tool("writing.replace_selection", true)], Lang::Fr).speakable(sentence)
    }

    #[test]
    fn a_tool_behind_a_marker_with_no_space_is_said_by_its_label() {
        assert_eq!(
            said_with_the_label("*``` writing.replace_selection ").as_deref(),
            Some("« Remplacer le texte sélectionné »")
        );
    }

    #[test]
    fn a_tool_in_a_code_span_glued_to_a_word_is_said_by_its_label() {
        assert_eq!(
            said_with_the_label("* ``` writing.replace_selection ```x").as_deref(),
            Some("« Remplacer le texte sélectionné »x")
        );
    }

    #[test]
    fn a_tool_left_in_the_plain_text_is_never_said() {
        assert_eq!(
            said_with_the_label("_writing.replace_selection_").as_deref(),
            Some("« Remplacer le texte sélectionné »")
        );
        let mut unlabelled = knowing(&[tool("mail.sort", false)], Lang::Fr);
        assert_eq!(unlabelled.speakable("Je lance _mail.sort_."), None);
    }

    #[test]
    fn a_tools_name_glued_to_a_word_by_a_code_span_is_never_said() {
        let mut unlabelled = knowing(&[tool("writing.replace_selection", false)], Lang::Fr);
        // The code span loses its edge spaces, which glues « a » to the name.
        for line in [
            "a` writing.replace_selection_ `",
            "a`writing.replace_selection_`",
            r"a` writing.replace_selection\* `",
            // An escape inside the name, which the voice's text loses.
            r"a**writing.replace\_selection**",
            r"a**writing\.replace_selection**",
        ] {
            assert_eq!(said_with_the_label(line), None, "{line}");
            assert_eq!(unlabelled.speakable(line), None, "{line}");
        }
    }

    #[test]
    fn a_path_that_holds_a_tools_name_is_still_said() {
        let mut unlabelled = knowing(&[tool("writing.replace_selection", false)], Lang::Fr);
        let line = r"Ouvre C:\writing.replace_selection\a.";
        assert_eq!(said_with_the_label(line).as_deref(), Some(line));
        assert_eq!(unlabelled.speakable(line).as_deref(), Some(line));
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
    fn a_tool_in_an_underscore_emphasis_across_sentences_is_never_said() {
        for mark in ["_", "__"] {
            let opening = format!("{mark}writing.replace_selection est là.");
            let closing = format!("Voici writing.replace_selection{mark}.");
            assert_eq!(
                said_with_the_label(&opening).as_deref(),
                Some("« Remplacer le texte sélectionné » est là.")
            );
            assert_eq!(
                said_with_the_label(&closing).as_deref(),
                Some("Voici « Remplacer le texte sélectionné ».")
            );
            let mut unlabelled = knowing(&[tool("mail.sort", false)], Lang::Fr);
            assert_eq!(
                unlabelled.speakable(&format!("{mark}mail.sort trie.")),
                None
            );
            assert_eq!(
                unlabelled.speakable(&format!("Voici mail.sort{mark}.")),
                None
            );
        }
    }

    #[test]
    fn underscores_inside_a_word_are_kept() {
        // The last one writes its accent after its letter.
        let sentence = "Ouvre mon_fichier.txt, a__b, load_skillet et cafe\u{301}_menu.pdf.";
        assert_eq!(spoken(&[sentence]), [sentence]);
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
            let mut filter = knowing(&[tool(name, labelled)], lang);
            let line = format!("{before} {name} {after}");
            if let Some(said) = filter.speakable(&line) {
                prop_assert!(!said.contains("replace_selection"), "{:?}", said);
            }
        }

        #[test]
        fn a_tools_name_between_underscores_is_never_said(
            before in "[a-zA-Zé ,`*]{0,20}",
            opening in "_{0,3}",
            closing in "_{0,3}",
            after in "[a-zA-Zé ,`*.]{0,20}",
            labelled in any::<bool>(),
            lang in select(vec![Lang::Fr, Lang::En]),
        ) {
            let name = "writing.replace_selection";
            let mut filter = knowing(&[tool(name, labelled)], lang);
            let line = format!("{before} {opening}{name}{closing} {after}");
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
