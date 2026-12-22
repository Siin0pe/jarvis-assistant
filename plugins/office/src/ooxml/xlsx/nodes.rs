//! Reading the XML tree, for the workbook and for its cells.

use jarvis_ooxml::xml::{Element, Node};

/// An element's element children.
pub(super) fn elements(parent: &Element) -> impl Iterator<Item = &Element> {
    parent.children.iter().filter_map(|child| match child {
        Node::Element(element) => Some(element),
        _ => None,
    })
}

/// An element's element children, to change them.
pub(super) fn elements_mut(parent: &mut Element) -> impl Iterator<Item = &mut Element> {
    parent.children.iter_mut().filter_map(|child| match child {
        Node::Element(element) => Some(element),
        _ => None,
    })
}

/// An `xsd:boolean`.
pub(super) fn is_true(value: &str) -> bool {
    matches!(value, "1" | "true")
}
