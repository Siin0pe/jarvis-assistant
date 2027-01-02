//! Word through `COM`, the way its object model is meant to be driven from a
//! script: an `IDispatch` is called late-bound, Word's own `Find` does the
//! targeted replacement and formatting, and `TrackRevisions` is switched on
//! around every change.
//!
//! Every call runs on the blocking pool of the `MCP` server, so its `COM`
//! apartment is initialised and released on that same thread
//! (research `plugins.md`: a dedicated `STA` thread, here one per call).

use tokio_util::sync::CancellationToken;

use super::ports::Word;
use crate::com::{Dispatch, Value, with_app};
use crate::document::{Kind, OpenDocument, Selector};
use crate::edit::{Document, Edit, Occurrences, apply_edit};
use crate::error::OfficeError;
use crate::format::Format;
use crate::paths::matches;

/// Word's automation name, and how a refusal names it.
const PROGID: &str = "Word.Application";
const APP: &str = "Word";

/// `wdReplaceOne` in Word's object model.
const WD_REPLACE_ONE: i32 = 1;

/// `wdReplaceAll` in Word's object model.
const WD_REPLACE_ALL: i32 = 2;

/// `wdFindStop` in Word's object model.
const WD_FIND_STOP: i32 = 0;

/// `wdCollapseEnd`: a found range collapsed to its end, where the next search
/// starts.
const WD_COLLAPSE_END: i32 = 0;

/// At most how many occurrences one format change touches: a `Find` that
/// keeps returning the same match would otherwise loop forever.
const FORMAT_LIMIT: usize = 1_000;

/// The longest text Word's `FindText` and `ReplaceWith` take, in UTF-16
/// units.
const FIND_TEXT_LIMIT: usize = 255;

/// Word's `FindText` and `ReplaceWith` read `^` as the start of a code such as
/// `^p` or `^t`; a doubled `^` stands for a literal caret.
fn escape_caret(text: &str) -> String {
    text.replace('^', "^^")
}

/// Escapes `text` for Word's `Find` and refuses it when Word would not take
/// it, escaped carets counted.
fn word_text(text: &str, what: &str) -> Result<String, OfficeError> {
    let escaped = escape_caret(text);
    if escaped.encode_utf16().count() > FIND_TEXT_LIMIT {
        return Err(OfficeError::Invalid(format!(
            "the {what} is longer than Word's {FIND_TEXT_LIMIT}-character Find limit"
        )));
    }
    Ok(escaped)
}

/// The implementation of [`Word`] over `COM`.
#[derive(Debug)]
pub(crate) struct SystemWord;

impl Word for SystemWord {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        with_app(PROGID, APP, |application| {
            let documents = application.get("Documents")?.object()?;
            open_documents(&documents)
        })
    }

    fn read(&self, selector: &Selector) -> Result<String, OfficeError> {
        with_app(PROGID, APP, |application| {
            find_document(application, selector)?.text()
        })
    }

    fn edit(
        &self,
        selector: &Selector,
        edit: &Edit,
        cancel: &CancellationToken,
    ) -> Result<String, OfficeError> {
        with_app(PROGID, APP, |application| {
            let document = find_document(application, selector)?;
            apply_edit(&document, edit, cancel)
        })
    }
}

/// The open documents, in Word's order.
fn open_documents(collection: &Dispatch) -> Result<Vec<OpenDocument>, OfficeError> {
    let count = collection.get("Count")?.count()?;
    let mut open = Vec::new();
    for index in 1..=count {
        let document = collection
            .get_with("Item", vec![Value::integer(index)])?
            .object()?;
        open.push(OpenDocument {
            kind: Kind::Word,
            name: document.get("Name")?.text()?,
            path: document.get("FullName")?.text()?,
        });
    }
    Ok(open)
}

/// The open document `selector` names.
fn find_document(application: &Dispatch, selector: &Selector) -> Result<WordDocument, OfficeError> {
    let collection = application.get("Documents")?.object()?;
    let count = collection.get("Count")?.count()?;
    for index in 1..=count {
        let document = collection
            .get_with("Item", vec![Value::integer(index)])?
            .object()?;
        if is_document(selector, &document)? {
            return Ok(WordDocument { document });
        }
    }
    Err(OfficeError::NoDocument(selector.describe()))
}

/// Whether `document` is the one `selector` names.
fn is_document(selector: &Selector, document: &Dispatch) -> Result<bool, OfficeError> {
    matches(
        selector,
        &document.get("Name")?.text()?,
        &document.get("FullName")?.text()?,
    )
}

/// One open document, as the tools see it.
struct WordDocument {
    document: Dispatch,
}

impl WordDocument {
    /// The document's whole text.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when Word refuses the read.
    fn text(&self) -> Result<String, OfficeError> {
        let content = self.document.get("Content")?.object()?;
        content.get("Text")?.text()
    }
}

impl Document for WordDocument {
    fn track_changes(&self) -> Result<bool, OfficeError> {
        self.document.get("TrackRevisions")?.truth()
    }

    fn set_track_changes(&self, on: bool) -> Result<(), OfficeError> {
        self.document.put("TrackRevisions", Value::boolean(on))
    }

    fn replace(&self, find: &str, replace: &str, which: Occurrences) -> Result<(), OfficeError> {
        let scope = match which {
            Occurrences::All => WD_REPLACE_ALL,
            Occurrences::First => WD_REPLACE_ONE,
        };
        let pattern = word_text(find, "text to find")?;
        let replacement = word_text(replace, "replacement")?;
        let content = self.document.get("Content")?.object()?;
        let search = content.get("Find")?.object()?;
        let found = search
            .call_named(
                "Execute",
                vec![
                    ("FindText", Value::string(&pattern)),
                    ("ReplaceWith", Value::string(&replacement)),
                    ("Replace", Value::integer(scope)),
                    // Word keeps the direction of the user's last search.
                    ("Forward", Value::boolean(true)),
                    ("Wrap", Value::integer(WD_FIND_STOP)),
                ],
            )?
            .truth()?;
        if found {
            Ok(())
        } else {
            Err(OfficeError::NotFound(find.to_owned()))
        }
    }

    fn insert(&self, text: &str) -> Result<(), OfficeError> {
        let content = self.document.get("Content")?.object()?;
        content.call("InsertAfter", vec![Value::string(text)])?;
        Ok(())
    }

    fn format(&self, find: &str, format: &Format) -> Result<usize, OfficeError> {
        let pattern = word_text(find, "text to find")?;
        let content = self.document.get("Content")?.object()?;
        let search = content.get("Find")?.object()?;
        let mut count = 0_usize;
        while search
            .call_named(
                "Execute",
                vec![
                    ("FindText", Value::string(&pattern)),
                    ("Forward", Value::boolean(true)),
                    ("Wrap", Value::integer(WD_FIND_STOP)),
                ],
            )?
            .truth()?
        {
            let font = content.get("Font")?.object()?;
            apply_format(&font, format)?;
            // `Find` redefines the range to the match it found: left as it
            // is, the next search stays inside it and finds it again.
            content.call("Collapse", vec![Value::integer(WD_COLLAPSE_END)])?;
            count += 1;
            if count >= FORMAT_LIMIT {
                break;
            }
        }
        if count == 0 {
            Err(OfficeError::NotFound(find.to_owned()))
        } else {
            Ok(count)
        }
    }
}

/// Writes the formatting the model gave onto one `Font` object.
fn apply_format(font: &Dispatch, format: &Format) -> Result<(), OfficeError> {
    if let Some(bold) = format.bold {
        font.put("Bold", Value::boolean(bold))?;
    }
    if let Some(italic) = format.italic {
        font.put("Italic", Value::boolean(italic))?;
    }
    if let Some(underline) = format.underline {
        // `wdUnderlineSingle` is 1, not `True`'s -1.
        font.put("Underline", Value::integer(i32::from(u8::from(underline))))?;
    }
    if let Some(name) = &format.font {
        font.put("Name", Value::string(name))?;
    }
    if let Some(size) = format.size {
        font.put("Size", Value::number(size))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{FIND_TEXT_LIMIT, escape_caret, word_text};

    #[test]
    fn a_caret_is_doubled_so_word_finds_and_replaces_it_literally() {
        assert_eq!(escape_caret("x^2"), "x^^2");
        assert_eq!(escape_caret("^^"), "^^^^");
        assert_eq!(escape_caret("plain"), "plain");
    }

    #[test]
    fn a_text_longer_than_word_takes_is_refused_with_its_reason() {
        let longest = "a".repeat(FIND_TEXT_LIMIT);
        assert_eq!(
            word_text(&longest, "text to find").expect("255 characters fit"),
            longest
        );
        let error = word_text(&"a".repeat(FIND_TEXT_LIMIT + 1), "text to find")
            .expect_err("Word's Find takes at most 255 characters");
        assert!(
            error
                .to_string()
                .contains("longer than Word's 255-character Find limit"),
            "{error}"
        );
        // Doubled carets count toward the limit: 128 of them make 256.
        let carets = "^".repeat(FIND_TEXT_LIMIT / 2 + 1);
        assert!(word_text(&carets, "replacement").is_err());
    }
}
