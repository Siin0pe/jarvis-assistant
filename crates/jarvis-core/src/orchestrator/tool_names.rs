//! The tools' names in an answer: the model writes `reminders.create`, the
//! user reads and hears « Créer un rappel ». The voice and the text shown
//! share one list and one rule, so both say the same thing.

use std::sync::Arc;

use jarvis_protocol::{CoreToolName, Lang, ToolLabel};

use super::markdown::Markdown;
use crate::core_label::core_label;
use crate::plugins_tool::SpokenTool;

/// The names of the tools the model may write, each with what the user
/// reads in its place. A name is known only when it holds a `.` or a `_`,
/// as every tool's does: a plain word is speech.
#[derive(Debug)]
pub(super) struct ToolNames(Vec<ToolName>);

#[derive(Debug)]
struct ToolName {
    name: String,
    /// The tool's label in quotes; `None` for a tool that declares none.
    label: Option<String>,
}

/// What a text that starts a word holds.
enum Found<'a> {
    /// A tool's name of `len` bytes, and its label.
    Name { len: usize, label: &'a str },
    /// It may become a name, or a longer word: what follows decides.
    Undecided,
    /// No tool's name.
    Word,
}

impl ToolNames {
    /// The core's tools and the plugins' `tools`, labelled in `lang`.
    pub(super) fn new(tools: &[SpokenTool], lang: Lang) -> Self {
        // « “ » opens only: a `"` after « Done. » would close that sentence
        // for the splitter, and hold it back.
        let quoted = |label: &ToolLabel| match lang {
            Lang::Fr => format!("« {} »", label.fr),
            Lang::En => format!("“{}”", label.en),
        };
        let core = CoreToolName::ALL.into_iter().map(|tool| ToolName {
            name: tool.as_str().to_owned(),
            label: Some(quoted(&core_label(tool))),
        });
        let plugins = tools.iter().map(|tool| ToolName {
            name: tool.name.clone(),
            label: tool.label.as_ref().map(quoted),
        });
        Self::known(core.chain(plugins))
    }

    /// The core's tools with no label.
    pub(super) fn core_unlabelled() -> Self {
        Self::known(CoreToolName::ALL.into_iter().map(|tool| ToolName {
            name: tool.as_str().to_owned(),
            label: None,
        }))
    }

    fn known(names: impl Iterator<Item = ToolName>) -> Self {
        Self(
            names
                .filter(|tool| tool.name.contains(['.', '_']))
                .collect(),
        )
    }

    /// Whether `line` names a tool that has no label.
    pub(super) fn names_unlabelled(&self, line: &str) -> bool {
        self.0
            .iter()
            .filter(|tool| tool.label.is_none())
            .any(|tool| is_word_of(&tool.name, line))
    }

    /// Whether a tool's name that is a word of `source` is still written in
    /// `said`, even inside another word.
    pub(super) fn survives(&self, source: &str, said: &str) -> bool {
        self.0
            .iter()
            .any(|tool| said.contains(&tool.name) && is_word_of(&tool.name, source))
    }

    /// `sentence`, as the voice takes it, with the label of each tool it
    /// names in place of its name. No code block is followed here: the
    /// voice's filter reads the answer's lines as the screen does, and says
    /// nothing of a block nor of its fences.
    pub(super) fn said(&self, sentence: &str) -> String {
        self.whole(sentence, Markdown::ignoring_blocks())
    }

    /// What the screen shows of `text`, a whole answer: what the deltas of
    /// `ShownNames` must add up to.
    #[cfg(test)]
    fn labelled(&self, text: &str) -> String {
        self.whole(text, Markdown::default())
    }

    fn whole(&self, text: &str, mut read: Markdown) -> String {
        let mut shown = String::with_capacity(text.len());
        self.label_into(&mut shown, text, &mut read, true);
        shown
    }

    /// Appends `text` to `shown`, its tools labelled, and returns what must
    /// wait for the text that follows; nothing waits when `text` is the
    /// `last` one. `read` is what came ahead of `text`, moved past what goes
    /// out.
    fn label_into<'t>(
        &self,
        shown: &mut String,
        text: &'t str,
        read: &mut Markdown,
        last: bool,
    ) -> &'t str {
        let mut rest = text;
        while let Some(c) = rest.chars().next() {
            let found = if !read.verbatim() && starts_word(read.before()) {
                self.find(rest, last)
            } else {
                Found::Word
            };
            let len = match found {
                Found::Undecided => return rest,
                Found::Name { len, label } => {
                    shown.push_str(label);
                    len
                }
                Found::Word => {
                    shown.push(c);
                    c.len_utf8()
                }
            };
            for c in rest[..len].chars() {
                read.pass(c);
            }
            rest = &rest[len..];
        }
        rest
    }

    /// What `text`, which starts a word, starts with: the longest name, once
    /// no text to come can change it.
    fn find(&self, text: &str, last: bool) -> Found<'_> {
        let mut found = Found::Word;
        let mut longest = 0;
        for tool in &self.0 {
            let Some(label) = &tool.label else { continue };
            let Some(after) = text.strip_prefix(tool.name.as_str()) else {
                if !last && tool.name.starts_with(text) {
                    return Found::Undecided;
                }
                continue;
            };
            // « ui.show. » ends a sentence, or goes on as `ui.show.x`.
            if !last && matches!(after, "" | ".") {
                return Found::Undecided;
            }
            if ends_word(after) && tool.name.len() > longest {
                longest = tool.name.len();
                found = Found::Name {
                    len: longest,
                    label,
                };
            }
        }
        found
    }
}

/// Whether `name` stands as a word somewhere in `line`.
fn is_word_of(name: &str, line: &str) -> bool {
    line.match_indices(name).any(|(at, _)| {
        starts_word(line[..at].chars().next_back()) && ends_word(&line[at + name.len()..])
    })
}

/// Whether a name may start after `before`: `ui.show` is no name in
/// `menu.ui.show` nor in `xui.show`.
fn starts_word(before: Option<char>) -> bool {
    !before.is_some_and(|c| in_word(c) || c == '.')
}

/// Whether a name ends ahead of `after`: `ui.show.` at the end of a
/// sentence, but not `ui.shows`, `ui.show.x` nor `ui.show/x`.
fn ends_word(after: &str) -> bool {
    let mut after = after.chars();
    !after
        .next()
        .is_some_and(|c| in_word(c) || (c == '.' && after.next().is_some_and(in_word)))
}

/// Whether `c` goes on a word: the marks of a path, an address or a
/// hyphenated name do, so none is rewritten in its middle.
fn in_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '/' | '\\' | '-' | '@')
}

/// Labels the tools of an answer as it streams. A name can come cut between
/// two deltas, so a word that may become one waits for the next; any other
/// text goes out at once.
#[derive(Debug)]
pub(super) struct ShownNames {
    names: Arc<ToolNames>,
    /// The start of a word that may become a name, at most a name and a `.`.
    held: String,
    /// What came ahead of `held`.
    read: Markdown,
}

impl ShownNames {
    /// For one answer, none of it read yet.
    pub(super) fn new(names: Arc<ToolNames>) -> Self {
        Self {
            names,
            held: String::new(),
            read: Markdown::default(),
        }
    }

    /// The text `delta` lets out; empty while all of it waits.
    pub(super) fn feed(&mut self, delta: &str) -> String {
        let mut text = std::mem::take(&mut self.held);
        text.push_str(delta);
        let mut shown = String::with_capacity(text.len());
        let held = self
            .names
            .label_into(&mut shown, &text, &mut self.read, false);
        held.clone_into(&mut self.held);
        shown
    }

    /// What [`flush`](Self::flush) would let out now, the text still held:
    /// what an interruption, which comes from outside the turn, writes.
    pub(super) fn waiting(&self) -> String {
        let mut shown = String::with_capacity(self.held.len());
        if !self.held.is_empty() {
            self.names
                .label_into(&mut shown, &self.held, &mut self.read.clone(), true);
        }
        shown
    }

    /// What still waits, when no text follows it: ahead of a tool call, or at
    /// the end of the turn. The text after it starts a new line.
    pub(super) fn flush(&mut self) -> String {
        let held = std::mem::take(&mut self.held);
        let mut shown = String::with_capacity(held.len());
        self.names
            .label_into(&mut shown, &held, &mut self.read, true);
        self.read.break_line();
        shown
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;
    use crate::sentence::SentenceSplitter;

    fn names(lang: Lang) -> Arc<ToolNames> {
        let tool = |name: &str, label: Option<(&str, &str)>| SpokenTool {
            name: name.to_owned(),
            label: label.map(|(en, fr)| ToolLabel {
                en: en.to_owned(),
                fr: fr.to_owned(),
            }),
        };
        Arc::new(ToolNames::new(
            &[
                tool(
                    "reminders.create",
                    Some(("Create a reminder", "Créer un rappel")),
                ),
                tool("files.read", Some(("Read a file", "Lire un fichier"))),
                tool("files.read_pdf", Some(("Read a PDF", "Lire un PDF"))),
                tool("mail.sort", None),
                tool("weather", Some(("Weather", "Météo"))),
            ],
            lang,
        ))
    }

    /// What each delta lets out, then what the end does.
    fn shown(lang: Lang, deltas: &[&str]) -> Vec<String> {
        let mut shown = ShownNames::new(names(lang));
        let mut pieces: Vec<String> = deltas.iter().map(|delta| shown.feed(delta)).collect();
        pieces.push(shown.flush());
        pieces
    }

    #[test]
    fn a_name_is_shown_by_its_label_in_the_turns_language() {
        assert_eq!(
            shown(Lang::Fr, &["(via l'outil reminders.create)"]).concat(),
            "(via l'outil « Créer un rappel »)"
        );
        assert_eq!(
            shown(Lang::En, &["With reminders.create or ui.show."]).concat(),
            "With “Create a reminder” or “Show a view”."
        );
    }

    #[test]
    fn a_name_cut_between_two_deltas_waits_for_its_end() {
        assert_eq!(
            shown(Lang::Fr, &["Avec remin", "ders.cre", "ate", " !"]),
            ["Avec ", "", "", "« Créer un rappel » !", ""]
        );
    }

    #[test]
    fn a_dot_after_a_name_waits_to_know_whether_the_word_goes_on() {
        assert_eq!(
            shown(Lang::Fr, &["files.read", ".", " Fini"]),
            ["", "", "« Lire un fichier ». Fini", ""]
        );
        assert_eq!(
            shown(Lang::Fr, &["files.read.", "bak"]),
            ["", "files.read.bak", ""]
        );
    }

    #[test]
    fn the_longest_name_wins() {
        assert_eq!(
            shown(Lang::Fr, &["files.read", "_pdf "]),
            ["", "« Lire un PDF » ", ""]
        );
    }

    #[test]
    fn what_waits_goes_out_at_the_end() {
        assert_eq!(shown(Lang::Fr, &["un remin"]), ["un ", "remin"]);
        assert_eq!(
            shown(Lang::Fr, &["via ui.show."]),
            ["via ", "« Afficher une vue »."]
        );
    }

    #[test]
    fn a_text_after_a_flush_starts_a_new_word() {
        let mut shown = ShownNames::new(names(Lang::Fr));
        assert_eq!(shown.feed("Bon"), "Bon");
        assert_eq!(shown.flush(), "");
        assert_eq!(shown.feed("ui.show "), "« Afficher une vue » ");
    }

    #[test]
    fn a_text_with_no_tool_goes_out_at_once() {
        let deltas = ["Bonjour", " ! Il fait", " 20 °C", " à Paris.", " 🙂"];
        let mut expected = deltas.map(str::to_owned).to_vec();
        expected.push(String::new());
        assert_eq!(shown(Lang::Fr, &deltas), expected);
    }

    #[test]
    fn a_word_that_is_no_known_name_stays_as_written() {
        for text in [
            "Le fichier menu.ui.show et xui.show.",
            "Il y a ui.shows et ui.show.x ici.",
            "Je lance mail.sort sur ta boîte.",
            "Quel weather demain ?",
            "Voir https://example.com/docs/files.read ou files.read/a.",
            r"Ouvre skills/load_skill/main.py et C:\files.read\a.",
            "Le paquet my-files.read et files.read-only, moi@files.read.",
        ] {
            assert_eq!(shown(Lang::Fr, &[text]).concat(), text);
        }
    }

    #[test]
    fn a_code_block_stays_as_written() {
        let block = "Voici :\n```python\ntheme = settings.get(\"theme\")\n```\n";
        assert_eq!(
            shown(Lang::Fr, &[block, "Avec settings.get."]).concat(),
            format!("{block}Avec « Lire les réglages ».")
        );
        // The fence and the name cut between deltas, and tildes.
        assert_eq!(
            shown(Lang::Fr, &["~", "~~\nui.", "show\n~~", "~\nui.show"]).concat(),
            "~~~\nui.show\n~~~\n« Afficher une vue »"
        );
        // Marks inside a line open no block.
        assert_eq!(
            shown(Lang::Fr, &["`ui.show` et ``` ui.show"]).concat(),
            "`« Afficher une vue »` et ``` « Afficher une vue »"
        );
    }

    #[test]
    fn a_marker_with_no_space_opens_no_code_block() {
        for marker in ["*", "-", "+", "1.", "1)"] {
            assert_eq!(
                shown(Lang::Fr, &[&format!("{marker}```\nui.show")]).concat(),
                format!("{marker}```\n« Afficher une vue »")
            );
        }
    }

    #[test]
    fn a_fence_closes_only_its_own_block() {
        // Code within a line opens no block.
        assert_eq!(
            shown(Lang::Fr, &["```ui.show``` ouvre.\nPuis ui.show."]).concat(),
            "```ui.show``` ouvre.\nPuis « Afficher une vue »."
        );
        // A block in a list or a quote, and one that holds a shorter fence or
        // the other mark.
        for block in [
            "1. ```python\n   x = settings.get(1)\n   ```\n",
            "- ```\n  ui.show\n  ```\n",
            "> ```\n> ui.show\n> ```\n",
            "~~~\n```\nui.show\n~~~\n",
            "````\n```\nui.show\n````\n",
            "```\n``` non\nui.show\n```\n",
        ] {
            let text = format!("{block}Avec ui.show.");
            assert_eq!(
                shown(Lang::Fr, &[&text]).concat(),
                format!("{block}Avec « Afficher une vue ».")
            );
        }
    }

    #[test]
    fn a_quoted_block_ends_with_its_quote() {
        // A quote mark written in a block that is not quoted is code.
        let block = "```\n> ```\nui.show\n```\n";
        let text = format!("{block}Avec ui.show.");
        assert_eq!(
            shown(Lang::Fr, &[&text]).concat(),
            format!("{block}Avec « Afficher une vue ».")
        );
        // A quoted block left open ends with its quote.
        for left in [
            "> ```\n> ls\n\n",
            "> ```\n> ls\nPuis.\n",
            "> ```\n> ls\n",
            "> > ```\n> ",
        ] {
            let text = format!("{left}ui.show ok.");
            assert_eq!(
                shown(Lang::Fr, &[&text]).concat(),
                format!("{left}« Afficher une vue » ok.")
            );
        }
    }

    #[test]
    fn a_name_in_an_address_stays_as_written() {
        let address = "https://example.com/api?method=settings.get#ui.show";
        assert_eq!(
            shown(Lang::Fr, &["Voir https:/", &address[7..], " ou ui.show."]).concat(),
            format!("Voir {address} ou « Afficher une vue ».")
        );
    }

    #[test]
    fn an_english_label_ends_no_sentence_before_it() {
        let text = shown(Lang::En, &["Done. ui.show is next."]).concat();
        assert_eq!(SentenceSplitter::new().feed(&text), ["Done."]);
    }

    proptest! {
        #[test]
        fn the_cuts_between_deltas_change_nothing(
            parts in prop::collection::vec(
                prop::sample::select(vec![
                    "reminders.create", "files.read", "files.read_pdf", "ui.show", "mail.sort",
                    "remin", "ui", " ", ".", "_", "é", "🙂", "\n", "`", "```", "~", "/", ":", "- ", "1", ">",
                ]),
                0..12,
            ),
            cuts in prop::collection::vec(any::<prop::sample::Index>(), 0..6),
        ) {
            let text = parts.concat();
            let chars: Vec<char> = text.chars().collect();
            let mut cuts: Vec<usize> =
                cuts.iter().map(|cut| cut.index(chars.len() + 1)).collect();
            cuts.sort_unstable();
            let mut shown = ShownNames::new(names(Lang::Fr));
            let mut streamed = String::new();
            let mut from = 0;
            for to in cuts.into_iter().chain([chars.len()]) {
                streamed += &shown.feed(&chars[from..to].iter().collect::<String>());
                from = to;
            }
            streamed += &shown.flush();
            prop_assert_eq!(streamed, names(Lang::Fr).labelled(&text));
        }
    }
}
