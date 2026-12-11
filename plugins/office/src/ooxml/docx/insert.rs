//! Inserting text at the end of a closed Word document, as a tracked change.

use super::mark::Mark;
use super::names::WordElement;
use super::run::{push_text, run_view, without_change};
use crate::error::OfficeError;
use jarvis_ooxml::xml::{Document as XmlDocument, Element, Node};

/// Adds a paragraph of inserted text at the end of the body, before the
/// section properties.
///
/// # Errors
///
/// [`OfficeError::Invalid`] when the part has no `w:body`.
pub(super) fn insert_at_end(
    document: &mut XmlDocument,
    text: &str,
    mark: &mut Mark,
) -> Result<(), OfficeError> {
    let root = document.root_mut().ok_or_else(no_body)?;
    let body = root.child_mut("w:body").ok_or_else(no_body)?;
    let (paragraph_properties, run_properties) = {
        let template = body.children.iter().rev().find_map(|node| match node {
            Node::Element(element) if element.name == WordElement::Paragraph.as_str() => {
                Some(element)
            }
            _ => None,
        });
        (
            template.and_then(|paragraph| paragraph.child("w:pPr").cloned()),
            template.and_then(last_run_properties),
        )
    };
    let mut paragraph = Element::new("w:p");
    if let Some(properties) = paragraph_properties {
        paragraph.push(without_section(properties));
    }
    let mut inserted = mark.revision("w:ins");
    let mut run = Element::new("w:r");
    if let Some(properties) = run_properties {
        run.push(without_change(&properties));
    }
    push_text(&mut run, text);
    inserted.push(run);
    paragraph.push(inserted);
    let position = body
        .children
        .iter()
        .rposition(|node| {
            matches!(
                node,
                Node::Element(element) if element.name == WordElement::SectionProperties.as_str()
            )
        })
        .unwrap_or(body.children.len());
    body.children.insert(position, Node::Element(paragraph));
    Ok(())
}

/// The formatting of a paragraph's last text run, to give the inserted one the
/// same look.
fn last_run_properties(paragraph: &Element) -> Option<Element> {
    paragraph.children.iter().rev().find_map(|node| match node {
        Node::Element(element) if element.name == WordElement::Run.as_str() => {
            run_view(element).and_then(|run| run.rpr)
        }
        _ => None,
    })
}

fn no_body() -> OfficeError {
    OfficeError::Invalid("the document has no Word body".to_owned())
}

/// Paragraph properties without a section break: the copied paragraph must
/// not end the section a second time.
#[must_use]
fn without_section(mut properties: Element) -> Element {
    properties.children.retain(|node| {
        !matches!(
            node,
            Node::Element(element) if element.name == WordElement::SectionProperties.as_str()
        )
    });
    properties
}
