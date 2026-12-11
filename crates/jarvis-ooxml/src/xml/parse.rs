//! Reading an XML part into the tree: the parser, its events and the entities.

use quick_xml::Reader;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesRef, BytesStart, Event};

use super::tree::{Document, Element, MAX_DEPTH, Node, XmlError};

/// Reads one XML part.
///
/// # Errors
///
/// [`XmlError::Utf8`] when the part is not UTF-8, [`XmlError::Read`] when the
/// parser refuses it, [`XmlError::Entity`] for a reference XML does not
/// define or a character it forbids, [`XmlError::TooDeep`] when the part
/// nests past [`MAX_DEPTH`], and [`XmlError::NoRoot`] /
/// [`XmlError::Unbalanced`] when the document is not one element tree.
pub fn parse(bytes: &[u8]) -> Result<Document, XmlError> {
    let text = std::str::from_utf8(bytes).map_err(|_invalid_utf8| XmlError::Utf8)?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = Reader::from_str(text);
    let mut open: Vec<Element> = Vec::new();
    let mut nodes: Vec<Node> = Vec::new();
    loop {
        let event = reader
            .read_event()
            .map_err(|error| XmlError::Read(error.to_string()))?;
        match event {
            Event::Start(start) => {
                if open.len() >= MAX_DEPTH {
                    return Err(XmlError::TooDeep);
                }
                open.push(element(&start)?);
            }
            Event::Empty(start) => {
                if open.len() >= MAX_DEPTH {
                    return Err(XmlError::TooDeep);
                }
                let element = element(&start)?;
                push_node(&mut open, &mut nodes, Node::Element(element));
            }
            Event::End(_end) => {
                let element = open.pop().ok_or(XmlError::Unbalanced)?;
                push_node(&mut open, &mut nodes, Node::Element(element));
            }
            Event::Text(data) => {
                push_text(&mut open, &mut nodes, data.xml10_content().into_owned());
            }
            Event::GeneralRef(reference) => {
                let decoded = decode_reference(&reference)?;
                push_text(&mut open, &mut nodes, decoded);
            }
            Event::CData(data) => {
                push_node(
                    &mut open,
                    &mut nodes,
                    Node::CData(data.into_inner().into_owned()),
                );
            }
            Event::Comment(data) => {
                push_node(
                    &mut open,
                    &mut nodes,
                    Node::Comment(data.into_inner().into_owned()),
                );
            }
            Event::PI(data) => {
                push_node(
                    &mut open,
                    &mut nodes,
                    Node::Pi(data.into_inner().into_owned()),
                );
            }
            Event::Decl(declaration) => {
                push_node(
                    &mut open,
                    &mut nodes,
                    Node::Decl(declaration.as_ref().to_owned()),
                );
            }
            Event::DocType(document_type) => push_node(
                &mut open,
                &mut nodes,
                Node::DocType(document_type.into_inner().into_owned()),
            ),
            Event::Eof => break,
        }
    }
    if !open.is_empty() {
        return Err(XmlError::Unbalanced);
    }
    let document = Document { nodes };
    if document.root().is_none() {
        return Err(XmlError::NoRoot);
    }
    Ok(document)
}

/// Builds an element from a start tag, attributes kept raw and in order.
fn element(start: &BytesStart<'_>) -> Result<Element, XmlError> {
    let mut element = Element::new(start.name().as_ref());
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|error| XmlError::Read(error.to_string()))?;
        element.attrs.push((
            attribute.key.as_ref().to_owned(),
            attribute.value.as_ref().to_owned(),
        ));
    }
    Ok(element)
}

/// Adds a node to the element being built, or to the document at the top.
fn push_node(open: &mut [Element], nodes: &mut Vec<Node>, node: Node) {
    if let Some(parent) = open.last_mut() {
        parent.children.push(node);
    } else {
        nodes.push(node);
    }
}

/// Adds character data, joining it to the text just before it.
fn push_text(open: &mut [Element], nodes: &mut Vec<Node>, text: String) {
    let target = match open.last_mut() {
        Some(parent) => &mut parent.children,
        None => nodes,
    };
    if let Some(Node::Text(previous)) = target.last_mut() {
        previous.push_str(&text);
    } else {
        target.push(Node::Text(text));
    }
}

/// The character an entity reference stands for.
fn decode_reference(reference: &BytesRef<'_>) -> Result<String, XmlError> {
    let name = reference.as_ref();
    let code = if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        u32::from_str_radix(hex, 16).map_err(|_not_a_number| XmlError::Entity(name.to_owned()))?
    } else if let Some(decimal) = name.strip_prefix('#') {
        decimal
            .parse::<u32>()
            .map_err(|_not_a_number| XmlError::Entity(name.to_owned()))?
    } else {
        return resolve_predefined_entity(name)
            .map(str::to_owned)
            .ok_or_else(|| XmlError::Entity(name.to_owned()));
    };
    // `char::from_u32` refuses surrogates and the range past `U+10FFFF`;
    // `is_xml_char` also refuses the control characters and `U+FFFE` /
    // `U+FFFF` that XML 1.0 leaves out.
    char::from_u32(code)
        .filter(|character| is_xml_char(*character))
        .map(String::from)
        .ok_or_else(|| XmlError::Entity(name.to_owned()))
}

/// Whether XML 1.0 lets a character sit in a document, its `Char` production
/// (§2.2): tab, line feed, carriage return, and the three allowed ranges,
/// surrogates and `U+FFFE` / `U+FFFF` excluded.
#[must_use]
pub(crate) fn is_xml_char(character: char) -> bool {
    matches!(character, '\u{9}' | '\u{a}' | '\u{d}')
        || ('\u{20}'..='\u{d7ff}').contains(&character)
        || ('\u{e000}'..='\u{fffd}').contains(&character)
        || ('\u{10000}'..='\u{10ffff}').contains(&character)
}
