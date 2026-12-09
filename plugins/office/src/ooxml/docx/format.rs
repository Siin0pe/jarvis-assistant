//! Formatting a run, with the previous properties kept in a `w:rPrChange` so
//! Word shows the change as tracked.

use quick_xml::escape::escape;

use super::mark::Mark;
use crate::error::OfficeError;
use crate::format::Format;
use jarvis_ooxml::xml::{Element, Node};

/// The order of the children of `w:rPr` in the schema, so a property the
/// plugin adds sits where Word expects it.
const RPR_ORDER: &[&str] = &[
    "w:rStyle",
    "w:rFonts",
    "w:b",
    "w:bCs",
    "w:i",
    "w:iCs",
    "w:caps",
    "w:smallCaps",
    "w:strike",
    "w:dstrike",
    "w:outline",
    "w:shadow",
    "w:emboss",
    "w:imprint",
    "w:noProof",
    "w:snapToGrid",
    "w:vanish",
    "w:webHidden",
    "w:color",
    "w:spacing",
    "w:w",
    "w:kern",
    "w:position",
    "w:sz",
    "w:szCs",
    "w:highlight",
    "w:u",
    "w:effect",
    "w:bdr",
    "w:shd",
    "w:fitText",
    "w:vertAlign",
    "w:rtl",
    "w:cs",
    "w:em",
    "w:lang",
    "w:eastAsianLayout",
    "w:specVanish",
    "w:oMath",
];

/// A run's properties with `format` applied.
///
/// # Errors
///
/// [`OfficeError::Invalid`] when the font size is outside the range `OOXML`
/// can write.
pub(super) fn format_rpr(
    previous: Option<&Element>,
    format: &Format,
    mark: &mut Mark,
) -> Result<Element, OfficeError> {
    let mut changed = previous.cloned().unwrap_or_else(|| Element::new("w:rPr"));
    changed
        .children
        .retain(|node| !matches!(node, Node::Element(element) if element.name == "w:rPrChange"));
    let old = changed.clone();
    if let Some(bold) = format.bold {
        set_value(&mut changed, "w:b", if bold { "true" } else { "false" });
    }
    if let Some(italic) = format.italic {
        set_value(&mut changed, "w:i", if italic { "true" } else { "false" });
    }
    if let Some(underline) = format.underline {
        set_value(
            &mut changed,
            "w:u",
            if underline { "single" } else { "none" },
        );
    }
    if let Some(font) = &format.font {
        set_font(&mut changed, font);
    }
    if let Some(size) = format.size {
        let half_points = (size * 2.0).round();
        if !(1.0..=3276.0).contains(&half_points) {
            return Err(OfficeError::Invalid(
                "the font size must be between 0.5 and 1638 points".to_owned(),
            ));
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "the size was just checked to lie in 1..=3276"
        )]
        let half_points = half_points as u32;
        let value = half_points.to_string();
        set_value(&mut changed, "w:sz", &value);
        set_value(&mut changed, "w:szCs", &value);
    }
    let mut change = mark.revision("w:rPrChange");
    change.push(old);
    changed.push(change);
    Ok(changed)
}

/// Sets one `w:val` property of a run, adding it in schema order when missing.
fn set_value(rpr: &mut Element, name: &str, value: &str) {
    let existing = rpr
        .children
        .iter()
        .position(|node| matches!(node, Node::Element(element) if element.name == name));
    let Some(index) = existing else {
        let mut element = Element::new(name);
        element.set_attr("w:val", value);
        insert_ordered(rpr, element);
        return;
    };
    if let Some(Node::Element(element)) = rpr.children.get_mut(index) {
        element.set_attr("w:val", value);
    }
}

/// Sets the font of a run, on its existing `w:rFonts` or a new one.
fn set_font(rpr: &mut Element, font: &str) {
    let font = escape(font);
    let existing = rpr
        .children
        .iter()
        .position(|node| matches!(node, Node::Element(element) if element.name == "w:rFonts"));
    let Some(index) = existing else {
        let mut element = Element::new("w:rFonts");
        element.set_attr("w:ascii", &font);
        element.set_attr("w:hAnsi", &font);
        insert_ordered(rpr, element);
        return;
    };
    if let Some(Node::Element(element)) = rpr.children.get_mut(index) {
        element.set_attr("w:ascii", &font);
        element.set_attr("w:hAnsi", &font);
    }
}

/// Inserts a property where the `w:rPr` schema puts it.
fn insert_ordered(rpr: &mut Element, element: Element) {
    let order = rpr_order(&element.name);
    let position = rpr
        .children
        .iter()
        .position(|node| match node {
            Node::Element(existing) => rpr_order(&existing.name) > order,
            _ => false,
        })
        .unwrap_or(rpr.children.len());
    rpr.children.insert(position, Node::Element(element));
}

/// Where a property sits among the children of `w:rPr`.
fn rpr_order(name: &str) -> usize {
    RPR_ORDER
        .iter()
        .position(|known| *known == name)
        .unwrap_or(usize::MAX)
}
