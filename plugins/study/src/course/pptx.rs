//! A `PowerPoint` course file, slide by slide, through the OOXML package.

use std::collections::HashMap;
use std::path::Path;

use jarvis_ooxml::Package;
use jarvis_ooxml::xml::{self, Element, Node};
use tokio_util::sync::CancellationToken;

use crate::course::limit::{Extracted, Taken, take};
use crate::course::model::Page;
use crate::error::StudyError;

/// The part that lists the presentation's slides in order.
const PRESENTATION_PART: &str = "ppt/presentation.xml";

/// The relationships of the presentation part.
const PRESENTATION_RELS: &str = "ppt/_rels/presentation.xml.rels";

/// The text of each slide, the presentation's slide count, and whether the
/// text was cut.
pub(crate) fn read(
    path: &Path,
    cancel: &CancellationToken,
    max_text: usize,
) -> Result<Extracted, StudyError> {
    let package = Package::new(path.to_path_buf());
    let presentation = package.read_part(PRESENTATION_PART)?;
    let relationships = package.read_part(PRESENTATION_RELS)?;
    let links = parse_relationships(&relationships, path)?;
    let order = slide_order(&presentation, path)?;
    let total = order.len();
    let mut pages = Vec::new();
    let mut used = 0;
    let mut truncated = false;
    for (index, id) in order.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(StudyError::Cancelled);
        }
        let target = links.get(id).ok_or_else(|| StudyError::Source {
            path: display(path),
            reason: format!("no relationship {id:?} for a slide"),
        })?;
        let bytes = package.read_part(&slide_part(target))?;
        let text = slide_text(&bytes, path)?;
        let Taken { text, cut } = take(&text, max_text.saturating_sub(used));
        used = used.saturating_add(text.len());
        pages.push(Page {
            number: u32::try_from(index.saturating_add(1)).unwrap_or(u32::MAX),
            text,
        });
        if cut || used >= max_text {
            truncated = true;
            break;
        }
    }
    if pages.len() < total {
        truncated = true;
    }
    Ok(Extracted {
        pages,
        total,
        truncated,
    })
}

/// The relationship ids of the slides, in the presentation's order.
fn slide_order(bytes: &[u8], path: &Path) -> Result<Vec<String>, StudyError> {
    let document = parse(bytes, path)?;
    let mut order = Vec::new();
    for slide in elements_named(&document, "sldId") {
        order.push(attribute(slide, "r:id", path)?);
    }
    Ok(order)
}

/// The target of each relationship, by its id.
fn parse_relationships(bytes: &[u8], path: &Path) -> Result<HashMap<String, String>, StudyError> {
    let document = parse(bytes, path)?;
    let mut links = HashMap::new();
    for link in elements_named(&document, "Relationship") {
        links.insert(
            attribute(link, "Id", path)?,
            attribute(link, "Target", path)?,
        );
    }
    Ok(links)
}

/// An XML part as the shared tree reads it.
fn parse(bytes: &[u8], path: &Path) -> Result<xml::Document, StudyError> {
    xml::parse(bytes).map_err(|error| source(path, &error))
}

/// Every element whose name, without its prefix, is `local`, in order.
fn elements_named<'a>(document: &'a xml::Document, local: &str) -> Vec<&'a Element> {
    fn walk<'a>(element: &'a Element, local: &str, found: &mut Vec<&'a Element>) {
        if local_name(&element.name) == local {
            found.push(element);
        }
        for child in &element.children {
            if let Node::Element(child) = child {
                walk(child, local, found);
            }
        }
    }
    let mut found = Vec::new();
    if let Some(root) = document.root() {
        walk(root, local, &mut found);
    }
    found
}

/// An attribute that a slide entry must carry.
fn attribute(element: &Element, name: &str, path: &Path) -> Result<String, StudyError> {
    element
        .attr(name)
        .map(str::to_owned)
        .ok_or_else(|| StudyError::Source {
            path: display(path),
            reason: format!("a slide entry has no {name} attribute"),
        })
}

/// A name without its namespace prefix.
fn local_name(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

/// The package part a relationship's target names, from the `ppt/` folder.
fn slide_part(target: &str) -> String {
    let target = target.trim_start_matches("./");
    if let Some(rest) = target.strip_prefix('/') {
        rest.to_owned()
    } else {
        format!("ppt/{target}")
    }
}

/// The text of a slide: its runs, `<a:br>` as a line break, `<a:tab>` as a
/// tab, and a line break after each paragraph.
fn slide_text(bytes: &[u8], path: &Path) -> Result<String, StudyError> {
    let document = parse(bytes, path)?;
    let mut text = String::new();
    if let Some(root) = document.root() {
        collect(root, &mut text);
    }
    Ok(text)
}

/// Appends what `element` says to `text`.
fn collect(element: &Element, text: &mut String) {
    match local_name(&element.name) {
        "t" => text.push_str(&element.text()),
        "br" => text.push('\n'),
        "tab" => text.push('\t'),
        name => {
            for child in &element.children {
                if let Node::Element(child) = child {
                    collect(child, text);
                }
            }
            if name == "p" {
                text.push('\n');
            }
        }
    }
}

fn source(path: &Path, error: &impl std::fmt::Display) -> StudyError {
    StudyError::Source {
        path: display(path),
        reason: error.to_string(),
    }
}

fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
