//! A small XML tree over `quick-xml`: the parts of an `OOXML` package are read
//! into it, changed, and written back with the crate's own parser and writer.
//!
//! Only the element tree is modelled; the parser keeps the document's
//! prefixes, attributes, comments, CDATA sections and declaration as they
//! were, so a part the plugin only reads comes back unchanged.

use quick_xml::Reader;
use quick_xml::Writer;
use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{
    BytesCData, BytesDecl, BytesEnd, BytesPI, BytesRef, BytesStart, BytesText, Event,
};

/// Why an XML part could not be read or written.
#[derive(Debug, thiserror::Error)]
pub(crate) enum XmlError {
    /// The part is not UTF-8, as `OOXML` requires.
    #[error("the XML is not UTF-8")]
    Utf8,
    /// The parser refused the part.
    #[error("the XML could not be read: {0}")]
    Read(String),
    /// The writer refused the tree.
    #[error("the XML could not be written: {0}")]
    Write(String),
    /// A reference to an entity no XML defines.
    #[error("the entity &{0}; is not one XML defines")]
    Entity(String),
    /// A document with no root element.
    #[error("the XML has no root element")]
    NoRoot,
    /// A closing tag with no opening one, or a part left open.
    #[error("the XML closes an element that is not open")]
    Unbalanced,
}

/// One node of an XML part.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Node {
    /// An element and its children.
    Element(Element),
    /// Character data, with its entities already resolved.
    Text(String),
    /// A comment, as it stood between `<!--` and `-->`.
    Comment(String),
    /// A CDATA section, as it stood between `<![CDATA[` and `]]>`.
    CData(String),
    /// A processing instruction, without the `<?` and `?>`.
    Pi(String),
    /// The XML declaration, as it stood between `<?` and `?>`.
    Decl(String),
    /// A document type declaration, without `<!DOCTYPE` and `>`.
    DocType(String),
}

/// An element: its qualified name, its attributes in order, and its children.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Element {
    /// The qualified name, for example `w:p`.
    pub(crate) name: String,
    /// Its attributes, names and raw (still escaped) values, in order.
    pub(crate) attrs: Vec<(String, String)>,
    /// Its children, in document order.
    pub(crate) children: Vec<Node>,
}

impl Element {
    /// An element with no attribute and no child.
    #[must_use]
    pub(crate) fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }

    /// One attribute's raw value.
    #[must_use]
    pub(crate) fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key.as_str() == name)
            .map(|(_, value)| value.as_str())
    }

    /// Sets an attribute, replacing it in place or appending it. The value is
    /// written as given: escape what comes from the model or the document.
    pub(crate) fn set_attr(&mut self, name: &str, value: &str) {
        if let Some((_key, slot)) = self.attrs.iter_mut().find(|(key, _)| key.as_str() == name) {
            value.clone_into(slot);
        } else {
            self.attrs.push((name.to_owned(), value.to_owned()));
        }
    }

    /// The first direct child with this name.
    #[must_use]
    pub(crate) fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find_map(|child| match child {
            Node::Element(element) if element.name == name => Some(element),
            _ => None,
        })
    }

    /// The first direct child with this name, to change it.
    pub(crate) fn child_mut(&mut self, name: &str) -> Option<&mut Self> {
        self.children.iter_mut().find_map(|child| match child {
            Node::Element(element) if element.name == name => Some(element),
            _ => None,
        })
    }

    /// The character data held directly by this element.
    #[must_use]
    pub(crate) fn text(&self) -> String {
        let mut text = String::new();
        for child in &self.children {
            match child {
                Node::Text(part) | Node::CData(part) => text.push_str(part),
                _ => {}
            }
        }
        text
    }

    /// Adds an element child.
    pub(crate) fn push(&mut self, element: Self) {
        self.children.push(Node::Element(element));
    }
}

/// An XML part: its declaration, its root and whatever sits around them.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Document {
    /// The top-level nodes, in document order.
    pub(crate) nodes: Vec<Node>,
}

impl Document {
    /// The root element, where the document's content lives.
    #[must_use]
    pub(crate) fn root(&self) -> Option<&Element> {
        self.nodes.iter().find_map(|node| match node {
            Node::Element(element) => Some(element),
            _ => None,
        })
    }

    /// The root element, to change it.
    pub(crate) fn root_mut(&mut self) -> Option<&mut Element> {
        self.nodes.iter_mut().find_map(|node| match node {
            Node::Element(element) => Some(element),
            _ => None,
        })
    }

    /// The part as XML bytes.
    ///
    /// # Errors
    ///
    /// [`XmlError::Write`] when the writer refuses the tree.
    pub(crate) fn to_bytes(&self) -> Result<Vec<u8>, XmlError> {
        let mut writer = Writer::new(Vec::new());
        for node in &self.nodes {
            write_node(&mut writer, node)?;
        }
        Ok(writer.into_inner())
    }
}

/// Reads one XML part.
///
/// # Errors
///
/// [`XmlError::Utf8`] when the part is not UTF-8, [`XmlError::Read`] when the
/// parser refuses it, [`XmlError::Entity`] for an undefined entity, and
/// [`XmlError::NoRoot`] / [`XmlError::Unbalanced`] when the document is not
/// one element tree.
pub(crate) fn parse(bytes: &[u8]) -> Result<Document, XmlError> {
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
            Event::Start(start) => open.push(element(&start)?),
            Event::Empty(start) => {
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
    if let Some(hex) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
        let code = u32::from_str_radix(hex, 16)
            .map_err(|_not_a_number| XmlError::Entity(name.to_owned()))?;
        return char::from_u32(code)
            .map(String::from)
            .ok_or_else(|| XmlError::Entity(name.to_owned()));
    }
    if let Some(decimal) = name.strip_prefix('#') {
        let code = decimal
            .parse::<u32>()
            .map_err(|_not_a_number| XmlError::Entity(name.to_owned()))?;
        return char::from_u32(code)
            .map(String::from)
            .ok_or_else(|| XmlError::Entity(name.to_owned()));
    }
    resolve_predefined_entity(name)
        .map(str::to_owned)
        .ok_or_else(|| XmlError::Entity(name.to_owned()))
}

/// Writes one node and its children.
fn write_node(writer: &mut Writer<Vec<u8>>, node: &Node) -> Result<(), XmlError> {
    let written = match node {
        Node::Element(element) => {
            let mut start = BytesStart::new(element.name.as_str());
            start.extend_attributes(
                element
                    .attrs
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str())),
            );
            if element.children.is_empty() {
                writer.write_event(Event::Empty(start))
            } else {
                writer
                    .write_event(Event::Start(start))
                    .map_err(|error| XmlError::Write(error.to_string()))?;
                for child in &element.children {
                    write_node(writer, child)?;
                }
                writer.write_event(Event::End(BytesEnd::new(element.name.as_str())))
            }
        }
        Node::Text(text) => writer.write_event(Event::Text(BytesText::new(text))),
        Node::Comment(comment) => {
            writer.write_event(Event::Comment(BytesText::from_escaped(comment.as_str())))
        }
        Node::CData(data) => writer.write_event(Event::CData(BytesCData::new(data.as_str()))),
        Node::Pi(data) => writer.write_event(Event::PI(BytesPI::new(data.as_str()))),
        Node::Decl(declaration) => writer.write_event(Event::Decl(BytesDecl::from_start(
            BytesStart::from_content(declaration.as_str(), 3),
        ))),
        Node::DocType(data) => {
            writer.write_event(Event::DocType(BytesText::from_escaped(data.as_str())))
        }
    };
    written.map_err(|error| XmlError::Write(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_round_trips_with_its_entities_resolved() {
        let source = r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="w"><w:body><w:p><w:r><w:t>a &amp; b</w:t></w:r></w:p></w:body></w:document>"#;
        let document = parse(source.as_bytes()).expect("the part parses");
        let root = document.root().expect("a root");
        assert_eq!(root.name, "w:document");
        let text = root
            .child("w:body")
            .expect("a body")
            .child("w:p")
            .expect("a paragraph");
        let run = text.child("w:r").expect("a run");
        assert_eq!(run.child("w:t").expect("a text").text(), "a & b");
        let written = String::from_utf8(document.to_bytes().expect("the part writes"))
            .expect("its bytes are UTF-8");
        assert!(written.contains("a &amp; b"), "{written}");
    }

    #[test]
    fn an_undefined_entity_is_refused() {
        let error = parse(b"<a>&unknown;</a>").expect_err("the entity is unknown");
        assert!(
            matches!(&error, XmlError::Entity(name) if name == "unknown"),
            "{error:?}"
        );
    }

    #[test]
    fn a_document_without_a_root_is_refused() {
        let error = parse(b"<?xml version=\"1.0\"?>").expect_err("there is no root");
        assert!(matches!(&error, XmlError::NoRoot), "{error:?}");
    }

    #[test]
    fn a_declaration_and_a_comment_are_kept() {
        let source = "<?xml version=\"1.0\"?><!-- a note --><a/>";
        let document = parse(source.as_bytes()).expect("the part parses");
        let written = String::from_utf8(document.to_bytes().expect("the part writes"))
            .expect("its bytes are UTF-8");
        assert!(written.contains("<!-- a note -->"), "{written}");
        assert!(written.contains("<?xml version=\"1.0\"?>"), "{written}");
    }
}
