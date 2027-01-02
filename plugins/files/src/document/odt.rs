//! An `OpenDocument` text: one line per paragraph or heading, in the order of
//! `content.xml`. Comments and tracked deletions are not part of the text.

use jarvis_ooxml::Package;
use jarvis_ooxml::xml::{Element, Node};
use tokio_util::sync::CancellationToken;

use super::gathered::{Gathered, wanted};
use crate::error::FilesError;

pub(super) fn read(
    package: &Package,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<(), FilesError> {
    wanted(cancel)?;
    // A part is bounded, and so is how deep it nests.
    let content = package.load("content.xml")?;
    if let Some(root) = content.root() {
        blocks(root, cancel, out)?;
    }
    Ok(())
}

/// The paragraphs under `element`; `false` once the text is full.
fn blocks(
    element: &Element,
    cancel: &CancellationToken,
    out: &mut Gathered,
) -> Result<bool, FilesError> {
    for child in element.elements() {
        let more = match child.name.as_str() {
            "text:p" | "text:h" => {
                wanted(cancel)?;
                let mut line = String::new();
                inline(child, &mut line, out.room());
                out.line(&line)
            }
            "text:tracked-changes" | "office:annotation" => true,
            _ => blocks(child, cancel, out)?,
        };
        if !more {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The text of one paragraph. `max` bounds it: a run of spaces is written as
/// its count, which may be any number.
fn inline(element: &Element, line: &mut String, max: usize) {
    for node in &element.children {
        if line.len() >= max {
            return;
        }
        match node {
            Node::Text(text) | Node::CData(text) => line.push_str(text),
            Node::Element(child) => match child.name.as_str() {
                "text:s" => {
                    let count = child
                        .attr("text:c")
                        .and_then(|count| count.parse().ok())
                        .unwrap_or(1_usize);
                    line.extend(std::iter::repeat_n(' ', count.min(max - line.len())));
                }
                "text:tab" => line.push('\t'),
                "text:line-break" => line.push('\n'),
                "office:annotation" => {}
                // A footnote's or a text box's paragraph inside this one.
                "text:p" | "text:h" => {
                    line.push(' ');
                    inline(child, line, max);
                }
                _ => inline(child, line, max),
            },
            Node::Comment(_) | Node::Pi(_) | Node::Decl(_) | Node::DocType(_) => {}
        }
    }
}
