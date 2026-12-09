//! A `PowerPoint` course file, slide by slide, through the OOXML package.

use std::collections::HashMap;
use std::path::Path;

use jarvis_ooxml::Package;
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use tokio_util::sync::CancellationToken;

use crate::course::limit::take;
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
) -> Result<(Vec<Page>, usize, bool), StudyError> {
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
        let (text, cut) = take(text, max_text.saturating_sub(used));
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
    Ok((pages, total, truncated))
}

/// The presentation's slide ids, in the order `p:presentation.xml` lists them.
fn slide_order(bytes: &[u8], path: &Path) -> Result<Vec<String>, StudyError> {
    let mut reader = Reader::from_reader(bytes);
    let mut order = Vec::new();
    loop {
        match reader.read_event().map_err(|error| source(path, &error))? {
            Event::Start(start) | Event::Empty(start) => {
                if local_name(start.name().as_ref()) == b"sldId" {
                    order.push(attribute(&start, b"r:id", path)?);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(order)
}

/// The presentation's relationships, by id.
fn parse_relationships(bytes: &[u8], path: &Path) -> Result<HashMap<String, String>, StudyError> {
    let mut reader = Reader::from_reader(bytes);
    let mut links = HashMap::new();
    loop {
        match reader.read_event().map_err(|error| source(path, &error))? {
            Event::Start(start) | Event::Empty(start) => {
                if local_name(start.name().as_ref()) == b"Relationship" {
                    let id = attribute(&start, b"Id", path)?;
                    let target = attribute(&start, b"Target", path)?;
                    links.insert(id, target);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(links)
}

/// One attribute of a start tag, read as UTF-8.
fn attribute(start: &BytesStart<'_>, name: &[u8], path: &Path) -> Result<String, StudyError> {
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|error| source(path, &error))?;
        if attribute.key.as_ref() == name {
            return Ok(String::from_utf8_lossy(attribute.value.as_ref()).into_owned());
        }
    }
    Err(StudyError::Source {
        path: display(path),
        reason: format!(
            "a slide entry has no {} attribute",
            String::from_utf8_lossy(name)
        ),
    })
}

/// The element's name without its namespace prefix.
fn local_name(name: &[u8]) -> &[u8] {
    match name.iter().rposition(|&byte| byte == b':') {
        Some(index) => &name[index + 1..],
        None => name,
    }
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

/// The visible text of one slide: `a:t` text, a line break per `a:p`.
fn slide_text(bytes: &[u8], path: &Path) -> Result<String, StudyError> {
    let mut reader = Reader::from_reader(bytes);
    let mut text = String::new();
    let mut in_text = false;
    loop {
        match reader.read_event().map_err(|error| source(path, &error))? {
            Event::Start(start) => match local_name(start.name().as_ref()) {
                b"t" => in_text = true,
                b"br" => text.push('\n'),
                b"tab" => text.push('\t'),
                _ => {}
            },
            Event::Empty(start) => match local_name(start.name().as_ref()) {
                b"br" => text.push('\n'),
                b"tab" => text.push('\t'),
                b"p" => text.push('\n'),
                _ => {}
            },
            Event::Text(data) if in_text => text.push_str(&data.xml10_content()),
            Event::GeneralRef(reference) if in_text => {
                if let Ok(Some(character)) = reference.resolve_char_ref() {
                    text.push(character);
                } else if let Some(value) = quick_xml::escape::resolve_predefined_entity(&reference)
                {
                    text.push_str(value);
                }
            }
            Event::End(end) => match local_name(end.name().as_ref()) {
                b"t" => in_text = false,
                b"p" => text.push('\n'),
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(text)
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
