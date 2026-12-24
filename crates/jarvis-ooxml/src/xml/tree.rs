//! The XML tree itself: its nodes, elements and the document that holds them.

/// The deepest an element may sit in a part: its root counts as one level.
///
/// A Word, PowerPoint or Excel part nests a handful of levels; past this
/// bound the tree is refused rather than built, because walking or dropping
/// a deeper tree is recursive and a hostile part (read up to
/// [`MAX_PART_BYTES`](crate::MAX_PART_BYTES)) could otherwise nest millions
/// of elements and overflow the stack.
///
/// 128: `serde_json` 1.0.157 starts its deserializer at
/// `remaining_depth: 128` (`src/de.rs`), a published default for how deep a
/// parsed document may nest.
pub const MAX_DEPTH: usize = 128;

/// Why an XML part could not be read or written.
#[derive(Debug, thiserror::Error)]
pub enum XmlError {
    /// The part is not UTF-8, as `OOXML` requires.
    #[error("the XML is not UTF-8")]
    Utf8,
    /// The parser refused the part.
    #[error("the XML could not be read: {0}")]
    Read(String),
    /// A document nested past [`MAX_DEPTH`].
    #[error("the XML is nested too deep")]
    TooDeep,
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
pub enum Node {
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
pub struct Element {
    /// The qualified name, for example `w:p`.
    pub name: String,
    /// Its attributes, names and raw (still escaped) values, in order.
    pub attrs: Vec<(String, String)>,
    /// Its children, in document order.
    pub children: Vec<Node>,
}

impl Element {
    /// An element with no attribute and no child.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            // A copy: most callers pass a literal or a name borrowed from another tree.
            name: name.to_owned(),
            attrs: Vec::new(),
            children: Vec::new(),
        }
    }

    /// One attribute's raw value.
    #[must_use]
    pub fn attr(&self, name: &str) -> Option<&str> {
        self.attrs
            .iter()
            .find(|(key, _)| key.as_str() == name)
            .map(|(_, value)| value.as_str())
    }

    /// Sets an attribute, replacing it in place or appending it. The value is
    /// written as given: escape what comes from the model or the document.
    pub fn set_attr(&mut self, name: &str, value: &str) {
        if let Some((_key, slot)) = self.attrs.iter_mut().find(|(key, _)| key.as_str() == name) {
            value.clone_into(slot);
        } else {
            // Copies: most callers pass literals or values they keep.
            self.attrs.push((name.to_owned(), value.to_owned()));
        }
    }

    /// The first direct child with this name.
    #[must_use]
    pub fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find_map(|child| match child {
            Node::Element(element) if element.name == name => Some(element),
            _ => None,
        })
    }

    /// The first direct child with this name, to change it.
    pub fn child_mut(&mut self, name: &str) -> Option<&mut Self> {
        self.children.iter_mut().find_map(|child| match child {
            Node::Element(element) if element.name == name => Some(element),
            _ => None,
        })
    }

    /// Its name without the prefix, which each writer chooses.
    #[must_use]
    pub fn local_name(&self) -> &str {
        self.name
            .rsplit_once(':')
            .map_or(self.name.as_str(), |(_, local)| local)
    }

    /// Its element children, in order.
    pub fn elements(&self) -> impl Iterator<Item = &Self> {
        self.children.iter().filter_map(|child| match child {
            Node::Element(element) => Some(element),
            _ => None,
        })
    }

    /// Its element children, to change them.
    pub fn elements_mut(&mut self) -> impl Iterator<Item = &mut Self> {
        self.children.iter_mut().filter_map(|child| match child {
            Node::Element(element) => Some(element),
            _ => None,
        })
    }

    /// Whether an attribute holds a true `xsd:boolean`; false without it.
    #[must_use]
    pub fn flag(&self, name: &str) -> bool {
        matches!(self.attr(name), Some("1" | "true"))
    }

    /// The character data held directly by this element.
    #[must_use]
    pub fn text(&self) -> String {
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
    pub fn push(&mut self, element: Self) {
        self.children.push(Node::Element(element));
    }
}

/// An XML part: its declaration, its root and whatever sits around them.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// The top-level nodes, in document order.
    pub nodes: Vec<Node>,
}

impl Document {
    /// The root element, where the document's content lives.
    #[must_use]
    pub fn root(&self) -> Option<&Element> {
        self.nodes.iter().find_map(|node| match node {
            Node::Element(element) => Some(element),
            _ => None,
        })
    }

    /// The root element, to change it.
    pub fn root_mut(&mut self) -> Option<&mut Element> {
        self.nodes.iter_mut().find_map(|node| match node {
            Node::Element(element) => Some(element),
            _ => None,
        })
    }
}
