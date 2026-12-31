//! The changes a closed Word document takes: replace and format, each written
//! as a tracked change.

use super::format::format_rpr;
use super::mark::Mark;
use super::names::WordElement;
use super::run::{occurrences_of, push_deleted, push_inserted, push_run, run_view, without_change};
use crate::edit::Occurrences;
use crate::error::OfficeError;
use crate::format::Format;
use jarvis_ooxml::xml::{Element, Node};

/// Replaces the occurrences `which` names of `find`, paragraph after
/// paragraph, returning how many were changed.
#[must_use]
pub(super) fn replace_in(
    root: &mut Element,
    find: &str,
    replace: &str,
    which: Occurrences,
    mark: &mut Mark,
) -> usize {
    let mut left = which.limit();
    replace_below(root, find, replace, &mut left, mark)
}

/// Replaces under `element` in the order of [`for_each_paragraph`], the two
/// drawings of a text box taking the same occurrences.
fn replace_below(
    element: &mut Element,
    find: &str,
    replace: &str,
    left: &mut usize,
    mark: &mut Mark,
) -> usize {
    if element.name == "mc:AlternateContent" {
        let before = *left;
        let mut changed = 0;
        for branch in element.elements_mut() {
            let mut own = before;
            changed = replace_below(branch, find, replace, &mut own, mark).max(changed);
            *left = own.min(*left);
        }
        return changed;
    }
    let mut changed = 0;
    if element.name == WordElement::Paragraph.as_str() {
        changed += replace_in_container(element, find, replace, left, mark);
    }
    for child in element.elements_mut() {
        changed += replace_below(child, find, replace, left, mark);
    }
    changed
}

/// Formats every occurrence of `find` in every paragraph, returning how many
/// occurrences were changed.
///
/// # Errors
///
/// [`OfficeError::Invalid`] when a format value cannot be written to `OOXML`.
pub(super) fn format_in(
    root: &mut Element,
    find: &str,
    format: &Format,
    mark: &mut Mark,
) -> Result<usize, OfficeError> {
    let mut changed = 0;
    let mut failure = None;
    for_each_paragraph(root, &mut |paragraph| {
        if failure.is_some() {
            return;
        }
        match format_in_container(paragraph, find, format, mark) {
            Ok(count) => changed += count,
            Err(error) => failure = Some(error),
        }
    });
    match failure {
        Some(error) => Err(error),
        None => Ok(changed),
    }
}

/// Calls `visit` on each paragraph of the body, tables and text boxes included.
fn for_each_paragraph(element: &mut Element, visit: &mut impl FnMut(&mut Element)) {
    if element.name == WordElement::Paragraph.as_str() {
        visit(element);
    }
    for child in &mut element.children {
        if let Node::Element(child) = child {
            for_each_paragraph(child, visit);
        }
    }
}

/// Replaces the text of the runs directly held by `container`.
fn replace_in_container(
    container: &mut Element,
    find: &str,
    replace: &str,
    left: &mut usize,
    mark: &mut Mark,
) -> usize {
    let mut changed = 0;
    let children = std::mem::take(&mut container.children);
    let mut kept = Vec::with_capacity(children.len());
    let mut group: Vec<Element> = Vec::new();
    for node in children {
        match node {
            Node::Element(element) if run_view(&element).is_some() => group.push(element),
            Node::Element(mut element) => {
                changed += flush_replace(&mut group, find, replace, left, mark, &mut kept);
                if is_wrapper(&element.name) {
                    changed += replace_in_container(&mut element, find, replace, left, mark);
                }
                kept.push(Node::Element(element));
            }
            other => {
                changed += flush_replace(&mut group, find, replace, left, mark, &mut kept);
                kept.push(other);
            }
        }
    }
    changed += flush_replace(&mut group, find, replace, left, mark, &mut kept);
    container.children = kept;
    changed
}

/// Formats the text of the runs directly held by `container`.
fn format_in_container(
    container: &mut Element,
    find: &str,
    format: &Format,
    mark: &mut Mark,
) -> Result<usize, OfficeError> {
    let mut changed = 0;
    let children = std::mem::take(&mut container.children);
    let mut kept = Vec::with_capacity(children.len());
    let mut group: Vec<Element> = Vec::new();
    for node in children {
        match node {
            Node::Element(element) if run_view(&element).is_some() => group.push(element),
            Node::Element(mut element) => {
                changed += flush_format(&mut group, find, format, mark, &mut kept)?;
                if is_wrapper(&element.name) {
                    changed += format_in_container(&mut element, find, format, mark)?;
                }
                kept.push(Node::Element(element));
            }
            other => {
                changed += flush_format(&mut group, find, format, mark, &mut kept)?;
                kept.push(other);
            }
        }
    }
    changed += flush_format(&mut group, find, format, mark, &mut kept)?;
    container.children = kept;
    Ok(changed)
}

/// Wraps the text of `find` in a tracked deletion and adds `replace` after it.
fn flush_replace(
    group: &mut Vec<Element>,
    find: &str,
    replace: &str,
    left: &mut usize,
    mark: &mut Mark,
    out: &mut Vec<Node>,
) -> usize {
    if group.is_empty() {
        return 0;
    }
    let Some(runs) = group.iter().map(run_view).collect::<Option<Vec<_>>>() else {
        out.extend(group.drain(..).map(Node::Element));
        return 0;
    };
    let mut full = String::new();
    let mut ranges = Vec::with_capacity(runs.len());
    for run in &runs {
        let start = full.len();
        full.push_str(&run.text);
        ranges.push((start, full.len()));
    }
    let mut occurrences = occurrences_of(&full, find);
    occurrences.truncate(*left);
    *left -= occurrences.len();
    if occurrences.is_empty() {
        out.extend(group.drain(..).map(Node::Element));
        return 0;
    }
    let starts: Vec<Option<Element>> = occurrences
        .iter()
        .map(|(start, _end)| {
            ranges
                .iter()
                .position(|(run_start, run_end)| start >= run_start && start < run_end)
                .and_then(|index| runs[index].rpr.clone())
        })
        .collect();
    for (index, run) in runs.iter().enumerate() {
        let (run_start, run_end) = ranges[index];
        let kept = run.rpr.as_ref().map(without_change);
        let mut cursor = run_start;
        for (occurrence, (start, end)) in occurrences.iter().enumerate() {
            if *end <= run_start || *start >= run_end {
                continue;
            }
            let from = (*start).max(run_start);
            let to = (*end).min(run_end);
            if from > cursor {
                push_run(
                    out,
                    kept.as_ref(),
                    &run.text[cursor - run_start..from - run_start],
                );
            }
            push_deleted(
                out,
                run.rpr.as_ref(),
                &run.text[from - run_start..to - run_start],
                mark,
            );
            cursor = to;
            if to == *end && !replace.is_empty() {
                push_inserted(out, starts[occurrence].as_ref(), replace, mark);
            }
        }
        if cursor < run_end {
            push_run(
                out,
                kept.as_ref(),
                &run.text[cursor - run_start..run_end - run_start],
            );
        }
    }
    group.clear();
    occurrences.len()
}

/// Formats the text of `find` with a tracked `w:rPrChange` on each piece.
fn flush_format(
    group: &mut Vec<Element>,
    find: &str,
    format: &Format,
    mark: &mut Mark,
    out: &mut Vec<Node>,
) -> Result<usize, OfficeError> {
    if group.is_empty() {
        return Ok(0);
    }
    let Some(runs) = group.iter().map(run_view).collect::<Option<Vec<_>>>() else {
        out.extend(group.drain(..).map(Node::Element));
        return Ok(0);
    };
    let mut full = String::new();
    let mut ranges = Vec::with_capacity(runs.len());
    for run in &runs {
        let start = full.len();
        full.push_str(&run.text);
        ranges.push((start, full.len()));
    }
    let occurrences = occurrences_of(&full, find);
    if occurrences.is_empty() {
        out.extend(group.drain(..).map(Node::Element));
        return Ok(0);
    }
    for (index, run) in runs.iter().enumerate() {
        let (run_start, run_end) = ranges[index];
        let kept = run.rpr.as_ref().map(without_change);
        let mut cursor = run_start;
        for (start, end) in &occurrences {
            if *end <= run_start || *start >= run_end {
                continue;
            }
            let from = (*start).max(run_start);
            let to = (*end).min(run_end);
            if from > cursor {
                push_run(
                    out,
                    kept.as_ref(),
                    &run.text[cursor - run_start..from - run_start],
                );
            }
            let formatted = format_rpr(run.rpr.as_ref(), format, mark)?;
            push_run(
                out,
                Some(&formatted),
                &run.text[from - run_start..to - run_start],
            );
            cursor = to;
        }
        if cursor < run_end {
            push_run(
                out,
                kept.as_ref(),
                &run.text[cursor - run_start..run_end - run_start],
            );
        }
    }
    group.clear();
    Ok(occurrences.len())
}

/// A wrapper that holds runs but is not one itself.
fn is_wrapper(name: &str) -> bool {
    matches!(
        name,
        "w:hyperlink" | "w:smartTag" | "w:sdtContent" | "w:fldSimple" | "w:customXml"
    )
}
