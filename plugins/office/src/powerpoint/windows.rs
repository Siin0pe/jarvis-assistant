//! `PowerPoint` through `COM`, the way its object model is meant to be driven
//! from a script: an `IDispatch` is called late-bound, and the text range of
//! each shape does its own replacement and insertion, so the shape's
//! formatting stays as it is.
//!
//! Every call runs on the blocking pool of the `MCP` server, so its `COM`
//! apartment is initialised and released on that same thread, as
//! Word's is.

use tokio_util::sync::CancellationToken;

use super::ports::{PowerPoint, PresentationEdit, Shape, Slide};
use crate::com::{Dispatch, Value, with_app};
use crate::document::{Kind, OpenDocument, Selector};
use crate::edit::Occurrences;
use crate::error::OfficeError;
use crate::paths::matches;

/// `PowerPoint`'s automation name, and how a refusal names it.
const PROGID: &str = "PowerPoint.Application";
const APP: &str = "PowerPoint";

/// At most how many replacements one shape takes, so a replacement that keeps
/// producing its own match cannot loop for ever.
const REPLACE_LIMIT: usize = 1000;

/// The implementation of [`PowerPoint`] over `COM`.
#[derive(Debug)]
pub(crate) struct SystemPowerPoint;

impl PowerPoint for SystemPowerPoint {
    fn list_open(&self) -> Result<Vec<OpenDocument>, OfficeError> {
        with_app(PROGID, APP, |application| {
            let presentations = application.get("Presentations")?.object()?;
            open_presentations(&presentations)
        })
    }

    fn read(&self, selector: &Selector, slide: Option<i32>) -> Result<Vec<Slide>, OfficeError> {
        with_app(PROGID, APP, |application| {
            let presentation = find_presentation(application, selector)?;
            let deck = presentation.get("Slides")?.object()?;
            let count = deck.get("Count")?.count()?;
            match slide {
                Some(number) => {
                    let number = checked_slide(number, count)?;
                    Ok(vec![read_slide(&deck, number)?])
                }
                None => (1..=count)
                    .map(|number| read_slide(&deck, number))
                    .collect(),
            }
        })
    }

    fn edit(
        &self,
        selector: &Selector,
        edit: &PresentationEdit,
        cancel: &CancellationToken,
    ) -> Result<String, OfficeError> {
        with_app(PROGID, APP, |application| {
            let presentation = find_presentation(application, selector)?;
            let deck = presentation.get("Slides")?.object()?;
            let count = deck.get("Count")?.count()?;
            match edit {
                PresentationEdit::Replace {
                    slide,
                    find,
                    replace,
                    which,
                } => {
                    let number = checked_slide(*slide, count)?;
                    replace_on_slide(&deck, number, find, replace, *which, cancel)
                }
                PresentationEdit::Insert { slide, shape, text } => {
                    let number = checked_slide(*slide, count)?;
                    insert_on_slide(&deck, number, *shape, text, cancel)
                }
            }
        })
    }
}

/// The open presentations, in `PowerPoint`'s order.
fn open_presentations(collection: &Dispatch) -> Result<Vec<OpenDocument>, OfficeError> {
    let count = collection.get("Count")?.count()?;
    let mut open = Vec::new();
    for index in 1..=count {
        let presentation = collection
            .get_with("Item", vec![Value::integer(index)])?
            .object()?;
        open.push(OpenDocument {
            kind: Kind::PowerPoint,
            name: presentation.get("Name")?.text()?,
            path: presentation.get("FullName")?.text()?,
        });
    }
    Ok(open)
}

/// The open presentation `selector` names.
fn find_presentation(application: &Dispatch, selector: &Selector) -> Result<Dispatch, OfficeError> {
    let collection = application.get("Presentations")?.object()?;
    let count = collection.get("Count")?.count()?;
    for index in 1..=count {
        let presentation = collection
            .get_with("Item", vec![Value::integer(index)])?
            .object()?;
        if matches(
            selector,
            &presentation.get("Name")?.text()?,
            &presentation.get("FullName")?.text()?,
        )? {
            return Ok(presentation);
        }
    }
    Err(OfficeError::NoDocument(selector.describe()))
}

/// Refuses a slide number the presentation does not have.
fn checked_slide(number: i32, count: i32) -> Result<i32, OfficeError> {
    if (1..=count).contains(&number) {
        Ok(number)
    } else {
        Err(OfficeError::NoSlide(number))
    }
}

/// One slide's text shapes.
fn read_slide(deck: &Dispatch, number: i32) -> Result<Slide, OfficeError> {
    let slide = deck
        .get_with("Item", vec![Value::integer(number)])?
        .object()?;
    let collection = slide.get("Shapes")?.object()?;
    let count = collection.get("Count")?.count()?;
    let mut found = Vec::new();
    for index in 1..=count {
        let shape = collection
            .get_with("Item", vec![Value::integer(index)])?
            .object()?;
        if !shape.get("HasTextFrame")?.truth()? {
            continue;
        }
        found.push(Shape {
            index,
            text: text_of(&shape)?,
        });
    }
    Ok(Slide {
        number,
        shapes: found,
    })
}

/// A shape's text range.
fn text_range(shape: &Dispatch) -> Result<Dispatch, OfficeError> {
    let frame = shape.get("TextFrame")?.object()?;
    frame.get("TextRange")?.object()
}

/// A shape's whole text.
fn text_of(shape: &Dispatch) -> Result<String, OfficeError> {
    text_range(shape)?.get("Text")?.text()
}

/// Replaces the occurrences `which` names on one slide, shape by shape.
fn replace_on_slide(
    deck: &Dispatch,
    slide_number: i32,
    find: &str,
    replace: &str,
    which: Occurrences,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let slide = deck
        .get_with("Item", vec![Value::integer(slide_number)])?
        .object()?;
    let collection = slide.get("Shapes")?.object()?;
    let count = collection.get("Count")?.count()?;
    let mut changed = 0_usize;
    for index in 1..=count {
        if cancel.is_cancelled() {
            return Err(OfficeError::Cancelled);
        }
        let shape = collection
            .get_with("Item", vec![Value::integer(index)])?
            .object()?;
        if !shape.get("HasTextFrame")?.truth()? {
            continue;
        }
        let range = text_range(&shape)?;
        if replace_in_shape(&range, find, replace, which.limit(), cancel)? {
            changed += 1;
            if which == Occurrences::First {
                break;
            }
        }
    }
    if changed == 0 {
        return Err(OfficeError::NotFound(find.to_owned()));
    }
    Ok(format!(
        "Replaced {} of {find:?} on slide {slide_number}.",
        which.words()
    ))
}

/// Replaces at most `limit` occurrences in one text range. `Replace` changes the first
/// match after a position and answers `Nothing` when there is none, so each
/// round starts where the last replacement ended: a replacement that holds
/// the text it replaces is not found again.
fn replace_in_shape(
    range: &Dispatch,
    find: &str,
    replace: &str,
    limit: usize,
    cancel: &CancellationToken,
) -> Result<bool, OfficeError> {
    let mut after = 0;
    let mut replaced = 0_usize;
    while replaced < limit.min(REPLACE_LIMIT) {
        if cancel.is_cancelled() {
            return Err(OfficeError::Cancelled);
        }
        let done = range.call(
            "Replace",
            vec![
                Value::string(find),
                Value::string(replace),
                Value::integer(after),
            ],
        )?;
        let Some(done) = done.optional_object()? else {
            break;
        };
        after = done.get("Start")?.count()? + done.get("Length")?.count()? - 1;
        replaced += 1;
    }
    Ok(replaced > 0)
}

/// Appends text to one shape of one slide.
fn insert_on_slide(
    deck: &Dispatch,
    slide_number: i32,
    shape_index: i32,
    text: &str,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    if cancel.is_cancelled() {
        return Err(OfficeError::Cancelled);
    }
    let slide = deck
        .get_with("Item", vec![Value::integer(slide_number)])?
        .object()?;
    let collection = slide.get("Shapes")?.object()?;
    let count = collection.get("Count")?.count()?;
    if !(1..=count).contains(&shape_index) {
        return Err(OfficeError::Invalid(format!(
            "no shape {shape_index} on slide {slide_number}"
        )));
    }
    let shape = collection
        .get_with("Item", vec![Value::integer(shape_index)])?
        .object()?;
    if !shape.get("HasTextFrame")?.truth()? {
        return Err(OfficeError::Invalid(format!(
            "shape {shape_index} on slide {slide_number} has no text"
        )));
    }
    if cancel.is_cancelled() {
        return Err(OfficeError::Cancelled);
    }
    text_range(&shape)?.call("InsertAfter", vec![Value::string(text)])?;
    Ok(format!(
        "Inserted the text at the end of shape {shape_index} of slide {slide_number}."
    ))
}
