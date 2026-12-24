//! The revision sheet: the structure the model fills, checked and turned into
//! a [`Document`] the plugin lays out itself.

use serde::Deserialize;

use crate::document::{Callout, CodeExample, Definition, Document, Format, Language, Part, Tone};
use crate::error::StudyError;

/// The most text a sheet may hold, all its fields together: 32 KiB, proposed.
/// A sheet of a few pages is far below, and the core bounds the model's whole
/// answer by the profile's context.
pub const MAX_SHEET_BYTES: usize = 32 * 1024;

/// The longest title a sheet or an exercises document takes: 200 characters,
/// proposed, the call rule's longest request when « Jarvis » does not open
/// the sentence.
pub const MAX_TITLE_CHARS: usize = 200;

/// The most sections a sheet holds: 16, proposed, a chapter's worth.
pub const MAX_SECTIONS: usize = 16;

/// The most entries of one list (points, definitions, examples, key points,
/// pitfalls): 16, proposed, what one page of a sheet shows.
pub const MAX_LIST_ITEMS: usize = 16;

/// The arguments of `study.write_sheet`, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SheetArgs {
    /// The file to write.
    pub(crate) path: String,
    /// Its format, PDF when the model gives none.
    #[serde(default)]
    pub(crate) format: Format,
    /// Whether the file opens once written.
    #[serde(default = "opens")]
    pub(crate) open: bool,
    /// The language of the labels the plugin adds.
    #[serde(default)]
    pub(crate) language: Language,
    /// The sheet's title.
    pub(crate) title: String,
    /// The course it comes from.
    #[serde(default)]
    pub(crate) course: Option<String>,
    /// What to remember, in a box at the top.
    #[serde(default)]
    pub(crate) key_points: Vec<String>,
    /// The sections, in order.
    pub(crate) sections: Vec<SectionArgs>,
    /// The mistakes to avoid, in a box after the sections.
    #[serde(default)]
    pub(crate) pitfalls: Vec<String>,
    /// The summary, in a box at the end.
    #[serde(default)]
    pub(crate) summary: Option<String>,
}

/// One section of a sheet, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct SectionArgs {
    /// The section's heading.
    heading: String,
    /// A short paragraph.
    #[serde(default)]
    text: Option<String>,
    /// Its points.
    #[serde(default)]
    points: Vec<String>,
    /// Its terms and what they mean.
    #[serde(default)]
    definitions: Vec<DefinitionArgs>,
    /// Its code examples.
    #[serde(default)]
    examples: Vec<ExampleArgs>,
    /// The course's pages it comes from: « page 3 ».
    #[serde(default)]
    pages: Option<String>,
}

/// A term and its meaning, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct DefinitionArgs {
    term: String,
    meaning: String,
}

/// A code example, from the model.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ExampleArgs {
    pub(crate) code: String,
    #[serde(default)]
    pub(crate) code_language: Option<String>,
    #[serde(default)]
    pub(crate) caption: Option<String>,
}

/// A document opens once written unless the model says otherwise.
pub(crate) const fn opens() -> bool {
    true
}

impl SheetArgs {
    /// The sheet as a document.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when the title is empty or too long, when there
    /// is no section, too many, or one without content, when a list is too
    /// long, or when the whole text is past [`MAX_SHEET_BYTES`].
    pub(crate) fn document(&self) -> Result<Document, StudyError> {
        let labels = self.language.labels();
        let mut budget = Budget::new("sheet", MAX_SHEET_BYTES);
        let title = checked_title(&self.title, "sheet")?;
        budget.take(&title)?;
        let course = budget.optional(self.course.as_deref())?;
        if self.sections.is_empty() {
            return Err(StudyError::Invalid(
                "the sheet has no section: give at least one, with its heading and points"
                    .to_owned(),
            ));
        }
        check_count(self.sections.len(), MAX_SECTIONS, "sections")?;
        let mut parts = Vec::new();
        let key_points = budget.list(&self.key_points, "keyPoints")?;
        if !key_points.is_empty() {
            parts.push(Part::Callout(Callout {
                tone: Tone::Key,
                title: labels.key_points.to_owned(),
                items: key_points,
            }));
        }
        for (index, section) in self.sections.iter().enumerate() {
            section.parts(index + 1, &mut budget, labels.source, &mut parts)?;
        }
        let pitfalls = budget.list(&self.pitfalls, "pitfalls")?;
        if !pitfalls.is_empty() {
            parts.push(Part::Callout(Callout {
                tone: Tone::Warning,
                title: labels.pitfalls.to_owned(),
                items: pitfalls,
            }));
        }
        if let Some(summary) = budget.optional(self.summary.as_deref())? {
            parts.push(Part::Callout(Callout {
                tone: Tone::Summary,
                title: labels.summary.to_owned(),
                items: vec![summary],
            }));
        }
        Ok(Document {
            kind: labels.sheet.to_owned(),
            title,
            course,
            language: self.language,
            parts,
        })
    }
}

impl SectionArgs {
    /// Appends the section's parts: its heading, text, points, definitions,
    /// examples and source.
    fn parts(
        &self,
        number: usize,
        budget: &mut Budget,
        source_label: &str,
        parts: &mut Vec<Part>,
    ) -> Result<(), StudyError> {
        let heading = self.heading.trim();
        if heading.is_empty() {
            return Err(StudyError::Invalid(format!(
                "section {number} has no heading"
            )));
        }
        budget.take(heading)?;
        let text = budget.optional(self.text.as_deref())?;
        let points = budget.list(&self.points, "points")?;
        check_count(self.definitions.len(), MAX_LIST_ITEMS, "definitions")?;
        check_count(self.examples.len(), MAX_LIST_ITEMS, "examples")?;
        let mut definitions = Vec::new();
        for definition in &self.definitions {
            let term = budget.optional(Some(definition.term.as_str()))?;
            let meaning = budget.optional(Some(definition.meaning.as_str()))?;
            if let (Some(term), Some(meaning)) = (term, meaning) {
                definitions.push(Definition { term, meaning });
            }
        }
        let mut examples = Vec::new();
        for example in &self.examples {
            if let Some(code) = budget.example(example)? {
                examples.push(code);
            }
        }
        if text.is_none() && points.is_empty() && definitions.is_empty() && examples.is_empty() {
            return Err(StudyError::Invalid(format!(
                "section {number} ({heading:?}) is empty: give it points, definitions, \
                 examples or text"
            )));
        }
        parts.push(Part::Heading(heading.to_owned()));
        if let Some(text) = text {
            parts.extend(paragraphs(&text));
        }
        if !points.is_empty() {
            parts.push(Part::Bullets(points));
        }
        if !definitions.is_empty() {
            parts.push(Part::Definitions(definitions));
        }
        parts.extend(examples.into_iter().map(Part::Code));
        if let Some(pages) = budget.optional(self.pages.as_deref())? {
            parts.push(Part::Source(format!("{source_label}{pages}")));
        }
        Ok(())
    }
}

/// The paragraphs of `text`, one per non-empty line.
pub(crate) fn paragraphs(text: &str) -> impl Iterator<Item = Part> + '_ {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| Part::Text(line.to_owned()))
}

/// A title the model composed for `what`, trimmed.
///
/// # Errors
///
/// [`StudyError::Invalid`] when the title is empty or longer than
/// [`MAX_TITLE_CHARS`] characters.
pub(crate) fn checked_title(title: &str, what: &str) -> Result<String, StudyError> {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    if title.is_empty() {
        return Err(StudyError::Invalid(format!("the {what}'s title is empty")));
    }
    if title.chars().count() > MAX_TITLE_CHARS {
        return Err(StudyError::Invalid(format!(
            "the {what}'s title is longer than {MAX_TITLE_CHARS} characters"
        )));
    }
    Ok(title)
}

/// Checks that a list of `what` holds at most `max` entries.
///
/// # Errors
///
/// [`StudyError::Invalid`] when it holds more.
pub(crate) fn check_count(count: usize, max: usize, what: &str) -> Result<(), StudyError> {
    if count > max {
        return Err(StudyError::Invalid(format!(
            "{what} holds {count} entries, more than {max}: keep the most useful ones"
        )));
    }
    Ok(())
}

/// The text a document may still take: each field is trimmed, a blank one
/// is left out, and the whole is bounded.
#[derive(Debug)]
pub(crate) struct Budget {
    /// What the document is, for the error.
    what: &'static str,
    /// The bytes left.
    left: usize,
    /// The bound, for the error.
    max: usize,
}

impl Budget {
    /// A budget of `max` bytes for a `what`.
    pub(crate) const fn new(what: &'static str, max: usize) -> Self {
        Self {
            what,
            left: max,
            max,
        }
    }

    /// Counts `text`.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when the document is past its bound.
    pub(crate) fn take(&mut self, text: &str) -> Result<(), StudyError> {
        self.left = self.left.checked_sub(text.len()).ok_or_else(|| {
            StudyError::Invalid(format!(
                "the {} is longer than {} KiB: shorten it",
                self.what,
                self.max >> 10
            ))
        })?;
        Ok(())
    }

    /// A field that may be absent or blank, trimmed and counted.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when the document is past its bound.
    pub(crate) fn optional(&mut self, text: Option<&str>) -> Result<Option<String>, StudyError> {
        match text.map(str::trim) {
            Some(text) if !text.is_empty() => {
                self.take(text)?;
                // A copy of the trimmed text only: the arguments keep theirs.
                Ok(Some(text.to_owned()))
            }
            _ => Ok(None),
        }
    }

    /// A list of points named `what`, its blank entries left out.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when it holds more than [`MAX_LIST_ITEMS`]
    /// entries or the document is past its bound.
    pub(crate) fn list(&mut self, items: &[String], what: &str) -> Result<Vec<String>, StudyError> {
        check_count(items.len(), MAX_LIST_ITEMS, what)?;
        let mut kept = Vec::with_capacity(items.len());
        for item in items {
            if let Some(item) = self.optional(Some(item.as_str()))? {
                kept.push(item.split_whitespace().collect::<Vec<_>>().join(" "));
            }
        }
        Ok(kept)
    }

    /// A code example, its lines kept as written; a blank one is left out.
    ///
    /// # Errors
    ///
    /// [`StudyError::Invalid`] when the document is past its bound.
    pub(crate) fn example(
        &mut self,
        example: &ExampleArgs,
    ) -> Result<Option<CodeExample>, StudyError> {
        let code = example.code.trim_end();
        let code = code.trim_start_matches(['\n', '\r']);
        if code.trim().is_empty() {
            return Ok(None);
        }
        self.take(code)?;
        // A copy of the trimmed code only: the arguments keep theirs.
        Ok(Some(CodeExample {
            language: self.optional(example.code_language.as_deref())?,
            code: code.to_owned(),
            caption: self.optional(example.caption.as_deref())?,
        }))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn args(value: serde_json::Value) -> SheetArgs {
        serde_json::from_value(value).expect("the arguments parse")
    }

    #[test]
    fn a_sheet_is_laid_out_in_its_parts() {
        let sheet = args(json!({
            "path": "/cours/fiche.pdf",
            "title": "  Les pointeurs ",
            "course": "TP Pointeurs",
            "keyPoints": ["Un pointeur garde une adresse.", "  "],
            "sections": [{
                "heading": "Déclarer",
                "text": "On déclare un pointeur avec une étoile.",
                "points": ["`int *p;`"],
                "definitions": [{ "term": "Adresse", "meaning": "La place d'une variable." }],
                "examples": [{ "code": "int x = 1;\nint *p = &x;", "codeLanguage": "c" }],
                "pages": "page 2"
            }],
            "pitfalls": ["Déréférencer NULL."],
            "summary": "Un pointeur est une adresse typée."
        }));
        assert_eq!(sheet.format, Format::Pdf);
        assert!(sheet.open);
        let document = sheet.document().expect("the sheet is valid");
        assert_eq!(document.kind, "Fiche de révision");
        assert_eq!(document.title, "Les pointeurs");
        assert_eq!(document.course.as_deref(), Some("TP Pointeurs"));
        assert_eq!(
            document.parts,
            [
                Part::Callout(Callout {
                    tone: Tone::Key,
                    title: "À retenir".to_owned(),
                    items: vec!["Un pointeur garde une adresse.".to_owned()],
                }),
                Part::Heading("Déclarer".to_owned()),
                Part::Text("On déclare un pointeur avec une étoile.".to_owned()),
                Part::Bullets(vec!["`int *p;`".to_owned()]),
                Part::Definitions(vec![Definition {
                    term: "Adresse".to_owned(),
                    meaning: "La place d'une variable.".to_owned(),
                }]),
                Part::Code(CodeExample {
                    language: Some("c".to_owned()),
                    code: "int x = 1;\nint *p = &x;".to_owned(),
                    caption: None,
                }),
                Part::Source("Source : page 2".to_owned()),
                Part::Callout(Callout {
                    tone: Tone::Warning,
                    title: "Pièges à éviter".to_owned(),
                    items: vec!["Déréférencer NULL.".to_owned()],
                }),
                Part::Callout(Callout {
                    tone: Tone::Summary,
                    title: "En résumé".to_owned(),
                    items: vec!["Un pointeur est une adresse typée.".to_owned()],
                }),
            ]
        );
    }

    #[test]
    fn an_english_sheet_takes_english_labels() {
        let sheet = args(json!({
            "path": "/course/sheet.md",
            "format": "md",
            "open": false,
            "language": "en",
            "title": "Pointers",
            "sections": [{ "heading": "Declaring", "points": ["A star."] }],
            "pitfalls": ["NULL."]
        }));
        assert_eq!(sheet.format, Format::Md);
        let document = sheet.document().expect("the sheet is valid");
        assert_eq!(document.kind, "Revision sheet");
        assert!(document.parts.contains(&Part::Callout(Callout {
            tone: Tone::Warning,
            title: "Pitfalls".to_owned(),
            items: vec!["NULL.".to_owned()],
        })));
    }

    #[test]
    fn a_sheet_without_content_is_refused() {
        for value in [
            json!({ "path": "/c/f.pdf", "title": " ", "sections": [{ "heading": "A", "points": ["x"] }] }),
            json!({ "path": "/c/f.pdf", "title": "T", "sections": [] }),
            json!({ "path": "/c/f.pdf", "title": "T", "sections": [{ "heading": "A" }] }),
            json!({ "path": "/c/f.pdf", "title": "T", "sections": [{ "heading": " ", "points": ["x"] }] }),
        ] {
            let error = args(value).document().expect_err("the sheet is refused");
            assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        }
    }

    #[test]
    fn a_sheet_past_its_limits_is_refused() {
        let long = "x".repeat(MAX_SHEET_BYTES);
        let too_many: Vec<String> = (0..=MAX_LIST_ITEMS).map(|n| format!("point {n}")).collect();
        for value in [
            json!({ "path": "/c/f.pdf", "title": "T", "sections": [{ "heading": "A", "points": [long] }] }),
            json!({ "path": "/c/f.pdf", "title": "T", "sections": [{ "heading": "A", "points": too_many }] }),
            json!({ "path": "/c/f.pdf", "title": "x".repeat(MAX_TITLE_CHARS + 1), "sections": [{ "heading": "A", "points": ["x"] }] }),
        ] {
            let error = args(value).document().expect_err("the sheet is refused");
            assert!(matches!(error, StudyError::Invalid(_)), "{error:?}");
        }
    }

    #[test]
    fn an_unknown_format_or_field_is_refused() {
        for value in [
            json!({ "path": "/c/f.odt", "format": "odt", "title": "T", "sections": [] }),
            json!({ "path": "/c/f.pdf", "title": "T", "content": "x", "sections": [] }),
        ] {
            assert!(serde_json::from_value::<SheetArgs>(value).is_err());
        }
    }
}
