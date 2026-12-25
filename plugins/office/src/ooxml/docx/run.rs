//! The runs a change reads and rebuilds, and how a piece of text becomes
//! `w:t`, `w:br` or `w:tab` children.

use super::mark::Mark;
use super::names::WordElement;
use jarvis_ooxml::xml::{Element, Node};

/// The runs the plugin reads and rebuilds: an optional `w:rPr` and text only.
pub(super) struct Run {
    pub(super) rpr: Option<Element>,
    pub(super) text: String,
}

/// A run whose children are only formatting and text, with its text joined.
#[must_use]
pub(super) fn run_view(element: &Element) -> Option<Run> {
    if element.name != WordElement::Run.as_str() {
        return None;
    }
    let mut rpr = None;
    let mut text = String::new();
    let mut has_text = false;
    let mut seen_content = false;
    for child in &element.children {
        match child {
            Node::Element(part)
                if part.name == WordElement::RunProperties.as_str() && !seen_content =>
            {
                rpr = Some(part.clone());
                seen_content = true;
            }
            Node::Element(part) if part.name == WordElement::Text.as_str() => {
                has_text = true;
                seen_content = true;
                text.push_str(&part.text());
            }
            // A rendering hint Word inserts at a page boundary: it is not the
            // run's content, and a rebuilt run does not need it.
            Node::Element(part) if part.name == WordElement::LastRenderedPageBreak.as_str() => {}
            Node::Text(part) if part.trim().is_empty() => {}
            _ => return None,
        }
    }
    if !has_text {
        return None;
    }
    Some(Run { rpr, text })
}

/// The non-overlapping occurrences of `find` in `text`, as byte ranges.
#[must_use]
pub(super) fn occurrences_of(text: &str, find: &str) -> Vec<(usize, usize)> {
    if find.is_empty() {
        return Vec::new();
    }
    text.match_indices(find)
        .map(|(start, matched)| (start, start + matched.len()))
        .collect()
}

/// Adds one run as it stands, with `text` and the run's own formatting.
pub(super) fn push_run(out: &mut Vec<Node>, rpr: Option<&Element>, text: &str) {
    if text.is_empty() {
        return;
    }
    let mut run = Element::new("w:r");
    if let Some(rpr) = rpr {
        run.push(rpr.clone());
    }
    push_text(&mut run, text);
    out.push(Node::Element(run));
}

/// Run properties without an earlier tracked change: a run split into pieces
/// must not repeat a revision id that already belongs to another run.
#[must_use]
pub(super) fn without_change(rpr: &Element) -> Element {
    // A copy: the document's tree and the runs split from this one still read `rpr`.
    let mut copy = rpr.clone();
    copy.children.retain(|node| {
        !matches!(
            node,
            Node::Element(element) if element.name == WordElement::RunPropertiesChange.as_str()
        )
    });
    copy
}

/// Adds a tracked deletion of one piece of a run.
pub(super) fn push_deleted(
    out: &mut Vec<Node>,
    rpr: Option<&Element>,
    text: &str,
    mark: &mut Mark,
) {
    let mut deleted = mark.revision("w:del");
    let mut run = Element::new("w:r");
    if let Some(rpr) = rpr {
        run.push(without_change(rpr));
    }
    let mut part = Element::new("w:delText");
    part.set_attr("xml:space", "preserve");
    // The new node owns its text, a slice of a run's.
    part.children.push(Node::Text(text.to_owned()));
    run.push(part);
    deleted.push(run);
    out.push(Node::Element(deleted));
}

/// Adds a tracked insertion of the replacement text.
pub(super) fn push_inserted(
    out: &mut Vec<Node>,
    rpr: Option<&Element>,
    text: &str,
    mark: &mut Mark,
) {
    let mut inserted = mark.revision("w:ins");
    let mut run = Element::new("w:r");
    if let Some(rpr) = rpr {
        run.push(without_change(rpr));
    }
    push_text(&mut run, text);
    inserted.push(run);
    out.push(Node::Element(inserted));
}

/// Adds text to a run as `w:t`, with `w:br` and `w:tab` where the text carries
/// a line break or a tab.
pub(super) fn push_text(run: &mut Element, text: &str) {
    let mut part = String::new();
    for character in text.chars() {
        match character {
            '\n' => {
                push_text_part(run, &mut part);
                run.push(Element::new("w:br"));
            }
            '\t' => {
                push_text_part(run, &mut part);
                run.push(Element::new("w:tab"));
            }
            other => part.push(other),
        }
    }
    push_text_part(run, &mut part);
}

fn push_text_part(run: &mut Element, part: &mut String) {
    if part.is_empty() {
        return;
    }
    let mut text = Element::new("w:t");
    text.set_attr("xml:space", "preserve");
    text.children.push(Node::Text(std::mem::take(part)));
    run.push(text);
}
