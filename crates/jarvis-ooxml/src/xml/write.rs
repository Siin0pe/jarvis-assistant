//! Writing the tree back as an XML part, with the crate's own writer.

use std::borrow::Cow;

use quick_xml::Writer;
use quick_xml::events::attributes::Attribute;
use quick_xml::events::{BytesCData, BytesDecl, BytesEnd, BytesPI, BytesStart, BytesText, Event};

use quick_xml::name::QName;

use super::tree::{Document, Node, XmlError};

impl Document {
    /// The part as XML bytes.
    ///
    /// # Errors
    ///
    /// [`XmlError::Write`] when the writer refuses the tree.
    pub fn to_bytes(&self) -> Result<Vec<u8>, XmlError> {
        let mut writer = Writer::new(Vec::new());
        for node in &self.nodes {
            write_node(&mut writer, node)?;
        }
        Ok(writer.into_inner())
    }
}

/// Writes one node and its children.
fn write_node(writer: &mut Writer<Vec<u8>>, node: &Node) -> Result<(), XmlError> {
    let written = match node {
        Node::Element(element) => {
            let mut start = BytesStart::new(element.name.as_str());
            // The tree keeps each value as the file writes it, already
            // escaped: a pair of texts would be escaped a second time.
            start.extend_attributes(element.attrs.iter().map(|(key, value)| Attribute {
                key: QName(key.as_str()),
                value: Cow::Borrowed(value.as_str()),
            }));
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
