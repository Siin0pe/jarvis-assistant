//! The edit plan: what a `docx.edit` asks, and the rule that every change is
//! made with Track Changes on and the user's setting restored afterwards.

use tokio_util::sync::CancellationToken;

use crate::error::OfficeError;
use crate::format::Format;

/// One change of a plan.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Edit {
    /// Replaces every occurrence of `find` with `replace`.
    Replace {
        /// The text to find.
        find: String,
        /// The text that takes its place.
        replace: String,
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

/// The changes one call asks for, applied in order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct EditPlan {
    /// The changes, in the order the model gave them.
    pub(crate) edits: Vec<Edit>,
}

/// What a Word document offers the plan. Implemented over `COM` in the
/// application and over a fake in the tests, so the rule is tested alone.
pub(crate) trait Document {
    /// Whether the document tracks its changes now.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when Word refuses the read.
    fn track_changes(&self) -> Result<bool, OfficeError>;

    /// Turns change tracking on or off.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when Word refuses the change.
    fn set_track_changes(&self, on: bool) -> Result<(), OfficeError>;

    /// Replaces every occurrence of `find`, with Track Changes on.
    ///
    /// # Errors
    ///
    /// `OfficeError::NotFound` when nothing matches, and
    /// `OfficeError::Word` when Word refuses the change.
    fn replace(&self, find: &str, replace: &str) -> Result<(), OfficeError>;

    /// Inserts `text` at the end of the document, with Track Changes on.
    ///
    /// # Errors
    ///
    /// `OfficeError::Word` when Word refuses the insertion.
    fn insert(&self, text: &str) -> Result<(), OfficeError>;

    /// Formats every occurrence of `find`, with Track Changes on.
    ///
    /// # Errors
    ///
    /// `OfficeError::NotFound` when nothing matches, and
    /// `OfficeError::Word` when Word refuses the change.
    fn format(&self, find: &str, format: &Format) -> Result<usize, OfficeError>;
}

/// Applies `plan` to `document`: Track Changes on before the first change,
/// the previous value restored once the last one is done, whatever happened
/// in between.
///
/// # Errors
///
/// [`OfficeError::NothingToDo`] for an empty plan, [`OfficeError::Cancelled`]
/// when the call is cancelled before or between two changes, the first
/// change's own error, and [`OfficeError::Restore`] when the setting could
/// not be put back after every change succeeded. A restore that fails after
/// a change failed does not hide the change's error.
pub(crate) fn apply_plan(
    document: &dyn Document,
    plan: &EditPlan,
    cancel: &CancellationToken,
) -> Result<Vec<String>, OfficeError> {
    if plan.edits.is_empty() {
        return Err(OfficeError::NothingToDo);
    }
    if cancel.is_cancelled() {
        return Err(OfficeError::Cancelled);
    }
    let previous = document.track_changes()?;
    document.set_track_changes(true)?;

    let mut report = Vec::with_capacity(plan.edits.len());
    let mut failure = None;
    for edit in &plan.edits {
        if cancel.is_cancelled() {
            failure = Some(OfficeError::Cancelled);
            break;
        }
        match apply_one(document, edit) {
            Ok(line) => report.push(line),
            Err(error) => {
                failure = Some(error);
                break;
            }
        }
    }

    let restored = document.set_track_changes(previous);
    if let Some(failure) = failure {
        return Err(failure);
    }
    restored.map_err(|source| OfficeError::Restore {
        previous,
        source: Box::new(source),
    })?;
    Ok(report)
}

/// One change, and the line that tells the model what it did.
fn apply_one(document: &dyn Document, edit: &Edit) -> Result<String, OfficeError> {
    match edit {
        Edit::Replace { find, replace } => {
            document.replace(find, replace)?;
            Ok(format!("Replaced every occurrence of {find:?}."))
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

    use super::*;

    /// A document that records what the plan asks of it.
    #[derive(Debug, Default)]
    struct FakeDocument {
        tracked: Cell<bool>,
        calls: RefCell<Vec<String>>,
        fail_replace: bool,
        fail_restore: bool,
        cancel_on_replace: Option<CancellationToken>,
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

        fn replace(&self, find: &str, replace: &str) -> Result<(), OfficeError> {
            self.calls
                .borrow_mut()
                .push(format!("replace:{find}:{replace}"));
            if let Some(cancel) = &self.cancel_on_replace {
                cancel.cancel();
            }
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
        }
    }

    fn plan(edits: Vec<Edit>) -> EditPlan {
        EditPlan { edits }
    }

    #[test]
    fn an_edit_turns_track_changes_on_then_restores_the_previous_value() {
        let document = FakeDocument::default();
        let report = apply_plan(
            &document,
            &plan(vec![
                replace("old", "new"),
                Edit::Format {
                    find: "new".to_owned(),
                    format: Format {
                        bold: Some(true),
                        ..Format::default()
                    },
                },
            ]),
            &CancellationToken::new(),
        )
        .expect("the plan applies");
        assert_eq!(report.len(), 2);
        let log = document.calls.borrow();
        let calls: Vec<&str> = log.iter().map(String::as_str).collect();
        assert_eq!(
            calls,
            [
                "track",
                "set:true",
                "replace:old:new",
                "format:new",
                "set:false",
            ]
        );
        assert!(!document.tracked.get());
    }

    #[test]
    fn a_document_that_tracked_changes_gets_them_back() {
        let document = FakeDocument {
            tracked: Cell::new(true),
            ..FakeDocument::default()
        };
        apply_plan(
            &document,
            &plan(vec![replace("old", "new")]),
            &CancellationToken::new(),
        )
        .expect("the plan applies");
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
        let error = apply_plan(
            &document,
            &plan(vec![replace("old", "new")]),
            &CancellationToken::new(),
        )
        .expect_err("the replacement was refused");
        assert!(matches!(error, OfficeError::Invalid(_)), "{error:?}");
        assert_eq!(
            document.calls.borrow().last().map(String::as_str),
            Some("set:false")
        );
    }

    #[test]
    fn a_cancelled_plan_touches_nothing() {
        let document = FakeDocument::default();
        let cancel = CancellationToken::new();
        cancel.cancel();
        let error = apply_plan(&document, &plan(vec![replace("old", "new")]), &cancel)
            .expect_err("the plan was cancelled");
        assert!(matches!(error, OfficeError::Cancelled), "{error:?}");
        assert!(document.calls.borrow().is_empty());
    }

    #[test]
    fn a_cancellation_between_two_changes_stops_and_restores() {
        let cancel = CancellationToken::new();
        let document = FakeDocument {
            cancel_on_replace: Some(cancel.clone()),
            ..FakeDocument::default()
        };
        let error = apply_plan(
            &document,
            &plan(vec![replace("old", "new"), replace("a", "b")]),
            &cancel,
        )
        .expect_err("the second change was cancelled");
        assert!(matches!(error, OfficeError::Cancelled), "{error:?}");
        let calls = document.calls.borrow();
        assert!(
            !calls.iter().any(|call| call.as_str() == "replace:a:b"),
            "{calls:?}"
        );
        assert_eq!(calls.last().map(String::as_str), Some("set:false"));
    }

    #[test]
    fn a_restore_that_fails_is_reported() {
        let document = FakeDocument {
            fail_restore: true,
            ..FakeDocument::default()
        };
        let error = apply_plan(
            &document,
            &plan(vec![replace("old", "new")]),
            &CancellationToken::new(),
        )
        .expect_err("the restore failed");
        assert!(matches!(
            error,
            OfficeError::Restore {
                previous: false,
                ..
            }
        ));
    }

    #[test]
    fn an_empty_plan_does_nothing() {
        let document = FakeDocument::default();
        let error = apply_plan(&document, &plan(Vec::new()), &CancellationToken::new())
            .expect_err("an empty plan is refused");
        assert!(matches!(error, OfficeError::NothingToDo), "{error:?}");
        assert!(document.calls.borrow().is_empty());
    }
}
