//! A PowerPoint file read and changed as `OOXML`, without PowerPoint: only the
//! slide that changes is written again, as for Word and Excel (ADR-0240).

mod text;

#[cfg(test)]
mod tests;

use tokio_util::sync::CancellationToken;

use jarvis_ooxml::package::Package;
use jarvis_ooxml::pptx::slide_parts;
use jarvis_ooxml::xml::{Element, is_xml_char};

use super::path::office_file;
use crate::error::OfficeError;
use crate::powerpoint::{PresentationEdit, Shape, Slide};

/// A presentation, with macros, or made to open as a show.
const EXTENSIONS: [&str; 3] = ["pptx", "pptm", "ppsx"];

const PRESENTATION: &str = "ppt/presentation.xml";

/// The text of every slide of a closed presentation, or of one.
///
/// # Errors
///
/// [`OfficeError::Path`] when the path cannot be resolved,
/// [`OfficeError::Invalid`] when it is not a PowerPoint file,
/// [`OfficeError::NoSlide`], and [`OfficeError::Document`] or
/// [`OfficeError::Io`] when the file cannot be read.
pub(crate) fn read(path: &str, slide: Option<i32>) -> Result<Vec<Slide>, OfficeError> {
    let package = Package::new(office_file(path, &EXTENSIONS)?);
    let parts = slide_parts(&package)?;
    if let Some(number) = slide {
        let part = part_of(&parts, number)?;
        return Ok(vec![read_slide(&package, part, number)?]);
    }
    (1..)
        .zip(&parts)
        .map(|(number, part)| read_slide(&package, part, number))
        .collect()
}

/// Applies one edit to a closed presentation, keeping the formatting of the
/// text it touches.
///
/// # Errors
///
/// Those of [`read()`], [`OfficeError::NotFound`] when nothing matches a
/// replacement, [`OfficeError::Invalid`] for a shape with no text, a text a
/// file cannot hold or a presentation locked by a password,
/// [`OfficeError::Cancelled`] when the call is cancelled before the file is
/// written, and [`OfficeError::Io`] when the file cannot be replaced.
pub(crate) fn edit(
    path: &str,
    edit: &PresentationEdit,
    cancel: &CancellationToken,
) -> Result<String, OfficeError> {
    let package = Package::new(office_file(path, &EXTENSIONS)?);
    let locked = package
        .load(PRESENTATION)?
        .root()
        .is_some_and(|root| child(root, "modifyVerifier").is_some());
    if locked {
        return Err(OfficeError::Invalid(
            "the presentation asks for a password to be changed".to_owned(),
        ));
    }
    let parts = slide_parts(&package)?;
    let (PresentationEdit::Replace { slide, .. } | PresentationEdit::Insert { slide, .. }) = edit;
    let part = part_of(&parts, *slide)?;
    let mut document = package.load(part)?;
    let root = document
        .root_mut()
        .ok_or_else(|| OfficeError::Invalid(format!("slide {slide} is empty")))?;
    let report = match edit {
        PresentationEdit::Replace {
            find,
            replace,
            which,
            ..
        } => {
            let mut left = which.limit();
            if text::replace_in(root, find, &checked(replace)?, &mut left) == 0 {
                return Err(OfficeError::NotFound(find.to_owned()));
            }
            format!(
                "Replaced {} of {find:?} on slide {slide}, in the file.",
                which.words()
            )
        }
        PresentationEdit::Insert { shape, text, .. } => {
            insert(root, *slide, *shape, &checked(text)?)?;
            format!("Inserted the text at the end of shape {shape} of slide {slide}, in the file.")
        }
    };
    let bytes = document.to_bytes().map_err(|error| OfficeError::Document {
        path: package.path().to_string_lossy().into_owned(),
        reason: error.to_string(),
    })?;
    if cancel.is_cancelled() {
        return Err(OfficeError::Cancelled);
    }
    package.replace_part(part, &bytes)?;
    Ok(report)
}

/// The part of the slide numbered `number`, 1-based.
fn part_of(parts: &[String], number: i32) -> Result<&str, OfficeError> {
    usize::try_from(number)
        .ok()
        .and_then(|number| parts.get(number.checked_sub(1)?))
        .map(String::as_str)
        .ok_or(OfficeError::NoSlide(number))
}

fn read_slide(package: &Package, part: &str, number: i32) -> Result<Slide, OfficeError> {
    let document = package.load(part)?;
    let shapes = document
        .root()
        .into_iter()
        .flat_map(shapes)
        .filter_map(|(index, shape)| {
            Some(Shape {
                index,
                text: text::text_of(shape)?,
            })
        })
        .collect();
    Ok(Slide { number, shapes })
}

/// The slide's shapes and their numbers, 1-based: every one counts, a picture
/// too, so a number is the one PowerPoint gives an open presentation.
fn shapes(slide: &Element) -> impl Iterator<Item = (i32, &Element)> {
    let tree = child(slide, "cSld").and_then(|content| child(content, "spTree"));
    (1..).zip(
        tree.into_iter()
            .flat_map(Element::elements)
            .filter(|element| is_shape(element)),
    )
}

/// The group that holds a slide's shapes also says its own name and place.
fn is_shape(element: &Element) -> bool {
    !matches!(element.local_name(), "nvGrpSpPr" | "grpSpPr" | "extLst")
}

/// Appends `text` to the shape numbered `index`.
fn insert(slide: &mut Element, number: i32, index: i32, text: &str) -> Result<(), OfficeError> {
    let shape = child_mut(slide, "cSld")
        .and_then(|content| child_mut(content, "spTree"))
        .and_then(|tree| {
            let place = usize::try_from(index).ok()?.checked_sub(1)?;
            tree.elements_mut()
                .filter(|element| is_shape(element))
                .nth(place)
        })
        .ok_or_else(|| OfficeError::Invalid(format!("no shape {index} on slide {number}")))?;
    let paragraphs = child_mut(shape, "txBody").ok_or_else(|| {
        OfficeError::Invalid(format!(
            "shape {index} on slide {number} has no text of its own to add to"
        ))
    })?;
    text::append(paragraphs, text);
    Ok(())
}

/// The first direct child with this name, whatever its prefix.
fn child<'a>(parent: &'a Element, name: &str) -> Option<&'a Element> {
    parent
        .elements()
        .find(|element| element.local_name() == name)
}

fn child_mut<'a>(parent: &'a mut Element, name: &str) -> Option<&'a mut Element> {
    parent
        .elements_mut()
        .find(|element| element.local_name() == name)
}

/// `text` when a file can hold it, its lines ended as a slide's are read.
fn checked(text: &str) -> Result<String, OfficeError> {
    let text = text.replace("\r\n", "\n");
    if text.chars().all(is_xml_char) {
        Ok(text)
    } else {
        Err(OfficeError::Invalid(
            "the text holds a control character".to_owned(),
        ))
    }
}
