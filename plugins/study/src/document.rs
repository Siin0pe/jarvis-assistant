//! A study document as the plugin lays it out: the parts a revision sheet and
//! the exercises are made of, whatever the file format they are written in.
//!
//! The model fills a structure (sections, key points, definitions, code
//! examples, pitfalls, summary); the plugin turns it into a [`Document`] and
//! renders it with its own template, so the layout never depends on the model.

mod format;
mod language;

use jarvis_protocol::Lang;

pub(crate) use self::format::Format;
pub(crate) use self::language::{DEFAULT_LANGUAGE, Labels, say};

/// A document ready to render.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Document {
    /// What kind of document it is, shown above the title: « Fiche de
    /// révision », « Exercices », « Corrigé ».
    pub(crate) kind: String,
    /// The document's title.
    pub(crate) title: String,
    /// The course it comes from, shown under the title.
    pub(crate) course: Option<String>,
    /// The language of the document, for the HTML `lang` attribute.
    pub(crate) language: Lang,
    /// The parts, in reading order.
    pub(crate) parts: Vec<Part>,
}

/// One part of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Part {
    /// A section heading.
    Heading(String),
    /// A heading inside a section: « Exercice 3 ».
    Subheading(String),
    /// A paragraph of text; text between backticks is code.
    Text(String),
    /// A list of points.
    Bullets(Vec<String>),
    /// Terms and what they mean.
    Definitions(Vec<Definition>),
    /// A code example.
    Code(CodeExample),
    /// A framed box: the key points, the pitfalls, the summary.
    Callout(Callout),
    /// Where in the course a section comes from.
    Source(String),
}

/// A term and what it means.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Definition {
    /// The term.
    pub(crate) term: String,
    /// What it means.
    pub(crate) meaning: String,
}

/// A code example.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CodeExample {
    /// The language's name, as the model gave it: `c`, `python`, `sql`.
    pub(crate) language: Option<String>,
    /// The code, its lines as written.
    pub(crate) code: String,
    /// A line under the code that says what it shows.
    pub(crate) caption: Option<String>,
}

/// A framed box of points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Callout {
    /// What the box holds, which sets its colour.
    pub(crate) tone: Tone,
    /// The box's title: « À retenir ».
    pub(crate) title: String,
    /// Its points; a box of one point shows it as a paragraph.
    pub(crate) items: Vec<String>,
}

/// What a framed box holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// What to remember.
    Key,
    /// The mistakes to avoid.
    Warning,
    /// The summary.
    Summary,
}

/// The pieces of a line of text: plain text, and code between backticks.
///
/// An unmatched backtick is kept as text.
pub(crate) fn inline(text: &str) -> Vec<(bool, &str)> {
    let mut pieces = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        if open > 0 {
            pieces.push((false, &rest[..open]));
        }
        if close > 0 {
            pieces.push((true, &after[..close]));
        }
        rest = &after[close + 1..];
    }
    if !rest.is_empty() {
        pieces.push((false, rest));
    }
    pieces
}

/// `text` without its backticks, for a format that shows no code style.
pub(crate) fn plain(text: &str) -> String {
    inline(text).into_iter().map(|(_, piece)| piece).collect()
}

#[cfg(test)]
mod tests {
    use super::{inline, plain};

    #[test]
    fn text_between_backticks_is_code() {
        assert_eq!(
            inline("`int *p` pointe sur `x`."),
            [
                (true, "int *p"),
                (false, " pointe sur "),
                (true, "x"),
                (false, ".")
            ]
        );
        assert_eq!(inline("a ` b"), [(false, "a ` b")]);
        assert_eq!(plain("le type `char`"), "le type char");
    }
}
