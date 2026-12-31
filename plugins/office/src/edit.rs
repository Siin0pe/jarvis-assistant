//! A Word edit: what a `docx.edit` asks, and the rule that the change is made
//! with Track Changes on and the user's setting restored afterwards.

use serde::Deserialize;
use tokio_util::sync::CancellationToken;

use crate::error::OfficeError;
use crate::format::Format;

/// Which occurrences of a text a replacement changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Occurrences {
    /// Every one.
    All,
    /// The first one only.
    First,
}

impl Occurrences {
    /// At most how many occurrences this changes.
    pub(crate) fn limit(self) -> usize {
        match self {
            Self::All => usize::MAX,
            Self::First => 1,
        }
    }

    /// How the line that tells the model what changed names them.
    pub(crate) fn words(self) -> &'static str {
        match self {
            Self::All => "every occurrence",
            Self::First => "the first occurrence",
        }
    }
}

/// The change one call asks for, each kind with the fields it needs.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(crate) enum Edit {
    /// Replaces occurrences of `find` with `replace`.
    Replace {
        /// The text to find.
        find: String,
        /// The text that takes its place.
        replace: String,
        /// Which occurrences change.
        which: Occurrences,
    },
    /// Inserts text at the end of the document.
    Insert {
        /// The text to add.
        text: String,
    },
    /// Applies `format` to every occurrence of `find`.
    Format {
        /// The text to find.
        find: String,
        /// The formatting to apply.
        format: Format,
    },
}

/// What a Word document offers an edit. Implemented over `COM` in the
/// application and over a fake in the tests, so the rule is tested alone.
pub(crate) trait Document {
    /// Whether the document tracks its changes now.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when Word refuses the read.
    fn track_changes(&self) -> Result<bool, OfficeError>;

    /// Turns change tracking on or off.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when Word refuses the change.
    fn set_track_changes(&self, on: bool) -> Result<(), OfficeError>;

    /// Replaces the occurrences `which` names of `find`, with Track Changes on.
    ///
    /// # Errors
    ///
    /// `OfficeError::NotFound` when nothing matches, and
    /// `OfficeError::App` when Word refuses the change.
    fn replace(&self, find: &str, replace: &str, which: Occurrences) -> Result<(), OfficeError>;

    /// Inserts `text` at the end of the document, with Track Changes on.
    ///
    /// # Errors
    ///
    /// `OfficeError::App` when Word refuses the insertion.
    fn insert(&self, text: &str) -> Result<(), OfficeError>;

    /// Formats every occurrence of `find`, with Track Changes on.
    ///
    /// # Errors
    ///
    /// `OfficeError::NotFound` when nothing matches, and
    /// `OfficeError::App` when Word refuses the change.
    fn format(&self, find: &str, format: &Format) -> Result<usize, OfficeError>;
}

/// Applies `edit` to `document`: Track Changes on before the change, the
/// previous value restored after it, whether it succeeded or not.
///
/// # Errors
///
/// [`OfficeError::Cancelled`] when the call is cancelled before the document
/// is touched, the change's own error, and [`OfficeError::Restore`] when the
/// setting could not be put back after the change succeeded. A restore that
/// fails after the change failed does not hide the change's error.
pub(crate) fn apply_edit(
    document: &dyn Document,
    edit: &Edit,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    if cancel.is_cancelled() {
        return Err(OfficeError::Cancelled);
    }
    let previous = document.track_changes()?;
    document.set_track_changes(true)?;

    let applied = apply_one(document, edit);
    let restored = document.set_track_changes(previous);
    let line = applied?;
    restored.map_err(|source| OfficeError::Restore {
        previous,
        source: Box::new(source),
    })?;
    Ok(line)
}

/// The change, and the line that tells the model what it did.
fn apply_one(document: &dyn Document, edit: &Edit) -> Result<String, OfficeError> {
    match edit {
        Edit::Replace {
            find,
            replace,
            which,
        } => {
            document.replace(find, replace, *which)?;
            Ok(format!("Replaced {} of {find:?}.", which.words()))
        }
        Edit::Insert { text } => {
            document.insert(text)?;
            Ok("Inserted the text at the end of the document.".to_owned())
        }
        Edit::Format { find, format } => {
            let count = document.format(find, format)?;
            Ok(format!("Formatted {count} occurrence(s) of {find:?}."))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};

    use super::{CancellationToken, Document, Edit, Format, Occurrences, OfficeError, apply_edit};

    /// A document that records what an edit asks of it.
    #[derive(Debug, Default)]
    struct FakeDocument {
        tracked: Cell<bool>,
        calls: RefCell<Vec<String>>,
        fail_replace: bool,
        fail_restore: bool,
    }

    impl Document for FakeDocument {
        fn track_changes(&self) -> Result<bool, OfficeError> {
            self.calls.borrow_mut().push("track".to_owned());
            Ok(self.tracked.get())
        }

        fn set_track_changes(&self, on: bool) -> Result<(), OfficeError> {
            self.calls.borrow_mut().push(format!("set:{on}"));
            if !on && self.fail_restore {
                return Err(OfficeError::Invalid("the restore was refused".to_owned()));
            }
            self.tracked.set(on);
            Ok(())
        }

        fn replace(
            &self,
            find: &str,
            replace: &str,
            which: Occurrences,
        ) -> Result<(), OfficeError> {
            self.calls
                .borrow_mut()
                .push(format!("replace:{find}:{replace}:{which:?}"));
            if self.fail_replace {
                return Err(OfficeError::Invalid(
                    "the replacement was refused".to_owned(),
                ));
            }
            Ok(())
        }

        fn insert(&self, text: &str) -> Result<(), OfficeError> {
            self.calls.borrow_mut().push(format!("insert:{text}"));
            Ok(())
        }

        fn format(&self, find: &str, _format: &Format) -> Result<usize, OfficeError> {
            self.calls.borrow_mut().push(format!("format:{find}"));
            Ok(2)
        }
    }

    fn replace(find: &str, replace: &str) -> Edit {
        Edit::Replace {
            find: find.to_owned(),
            replace: replace.to_owned(),
            which: Occurrences::All,
        }
    }

    #[test]
    fn an_edit_turns_track_changes_on_then_restores_the_previous_value() {
        let document = FakeDocument::default();
        let line = apply_edit(
            &document,
            &Edit::Format {
                find: "new".to_owned(),
                format: Format {
                    bold: Some(true),
                    ..Format::default()
                },
            },
            &CancellationToken::new(),
        )
        .expect("the edit applies");
        assert_eq!(line, "Formatted 2 occurrence(s) of \"new\".");
        let log = document.calls.borrow();
        let calls: Vec<&str> = log.iter().map(String::as_str).collect();
        assert_eq!(calls, ["track", "set:true", "format:new", "set:false"]);
        assert!(!document.tracked.get());
    }

    #[test]
    fn a_document_that_tracked_changes_gets_them_back() {
        let document = FakeDocument {
            tracked: Cell::new(true),
            ..FakeDocument::default()
        };
        apply_edit(&document, &replace("old", "new"), &CancellationToken::new())
            .expect("the edit applies");
        let calls = document.calls.borrow();
        assert_eq!(calls.first().map(String::as_str), Some("track"));
        assert_eq!(calls.last().map(String::as_str), Some("set:true"));
        assert!(document.tracked.get());
    }

    #[test]
    fn a_change_that_fails_still_restores_track_changes() {
        let document = FakeDocument {
            fail_replace: true,
            ..FakeDocument::default()
        };
        let error = apply_edit(&document, &replace("old", "new"), &CancellationToken::new())
            .expect_err("the replacement was refused");
        assert!(matches!(error, OfficeError::Invalid(_)), "{error:?}");
        assert_eq!(
            document.calls.borrow().last().map(String::as_str),
            Some("set:false")
        );
    }

    #[test]
    fn a_cancelled_edit_touches_nothing() {
        let document = FakeDocument::default();
        let cancel = CancellationToken::new();
        cancel.cancel();
        let error = apply_edit(&document, &replace("old", "new"), &cancel)
            .expect_err("the edit was cancelled");
        assert!(matches!(error, OfficeError::Cancelled), "{error:?}");
        assert!(document.calls.borrow().is_empty());
    }

    #[test]
    fn a_restore_that_fails_is_reported() {
        let document = FakeDocument {
            fail_restore: true,
            ..FakeDocument::default()
        };
        let error = apply_edit(&document, &replace("old", "new"), &CancellationToken::new())
            .expect_err("the restore failed");
        assert!(matches!(
            error,
            OfficeError::Restore {
                previous: false,
                ..
            }
        ));
    }
}
