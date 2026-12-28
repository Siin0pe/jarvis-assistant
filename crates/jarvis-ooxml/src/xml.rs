//! A small XML tree over `quick-xml`: the parts of an `OOXML` package are read
//! into it, changed, and written back with the crate's own parser and writer.
//!
//! Only the element tree is modelled; the parser keeps the document's
//! prefixes, attributes, comments, CDATA sections and declaration as they
//! were, so a part the plugin only reads comes back unchanged.
//!
//! This module re-exports the surface a caller uses: the tree's types, the
//! parser and the writer each live in a submodule of its own.

mod parse;
mod tree;
mod write;

pub use parse::{is_xml_char, parse};
pub use tree::{Document, Element, MAX_DEPTH, Node, XmlError};

#[cfg(test)]
mod tests {
    use super::{MAX_DEPTH, XmlError, parse};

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
    fn an_attribute_is_written_as_it_was_read() {
        let source = r#"<a link="https://e.org/?a=1&amp;b=2" said="&quot;l'été&quot; &lt;3"/>"#;
        let document = parse(source.as_bytes()).expect("the part parses");
        let written = String::from_utf8(document.to_bytes().expect("the part writes"))
            .expect("its bytes are UTF-8");
        assert_eq!(written, source);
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

    #[test]
    fn a_part_at_the_limit_is_read() {
        // 127 elements, an empty child and one more element at depth 128.
        let source = format!(
            "{}{}<a>{}{}",
            "<a>".repeat(MAX_DEPTH - 1),
            "<b/>",
            "</a>",
            "</a>".repeat(MAX_DEPTH - 1)
        );
        let document = parse(source.as_bytes()).expect("a part at the limit is read");
        assert_eq!(document.root().expect("a root").name, "a");
    }

    #[test]
    fn a_part_nested_past_the_limit_is_refused() {
        // Without the bound, the tree is built and its recursive walk or
        // drop can overflow the stack on a part of 64 MiB. An empty element
        // counts like an opening one: both would sit past the limit.
        let depth = MAX_DEPTH + 1;
        for source in [
            format!("{}{}", "<a>".repeat(depth), "</a>".repeat(depth)),
            format!(
                "{}{}{}",
                "<a>".repeat(MAX_DEPTH),
                "<b/>",
                "</a>".repeat(MAX_DEPTH)
            ),
        ] {
            let error = parse(source.as_bytes()).expect_err("past the limit");
            assert!(matches!(&error, XmlError::TooDeep), "{error:?}");
        }
    }

    #[test]
    fn a_reference_to_a_character_xml_forbids_is_refused() {
        for (source, expected) in [
            (&b"<a>&#0;</a>"[..], "#0"),
            (&b"<a>&#xFFFE;</a>"[..], "#xFFFE"),
        ] {
            let error = parse(source).expect_err("not an XML character");
            assert!(
                matches!(&error, XmlError::Entity(name) if name == expected),
                "{error:?}"
            );
        }
    }
}
