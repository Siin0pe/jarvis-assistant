//! The text of a slide: `a:p` paragraphs of `a:r` runs, each run with its own
//! formatting. A change edits the runs in place, so the formatting stays.

use jarvis_ooxml::xml::{Element, Node};

/// The text of a shape, a group or a table, a line per paragraph; `None` when
/// it cannot hold any.
pub(super) fn text_of(shape: &Element) -> Option<String> {
    let mut paragraphs = Vec::new();
    collect(shape, &mut paragraphs);
    (!paragraphs.is_empty()).then(|| paragraphs.join("\n"))
}

fn collect(element: &Element, paragraphs: &mut Vec<String>) {
    match element.local_name() {
        // The same shape again, for a program that cannot draw the first.
        "Fallback" => {}
        "p" => paragraphs.push(paragraph_text(element)),
        _ => {
            for child in element.elements() {
                collect(child, paragraphs);
            }
        }
    }
}

fn paragraph_text(paragraph: &Element) -> String {
    let mut text = String::new();
    for part in paragraph.elements() {
        match part.local_name() {
            // A field is a text the program keeps, such as the slide's number.
            "r" | "fld" => text.push_str(&run_text(part)),
            "br" => text.push('\n'),
            _ => {}
        }
    }
    text
}

fn run_text(run: &Element) -> String {
    run.elements()
        .filter(|element| element.local_name() == "t")
        .map(Element::text)
        .collect()
}

/// Replaces every occurrence of `find` in every paragraph under `element`, a
/// shape's second drawing included. How many there were.
pub(super) fn replace_in(element: &mut Element, find: &str, replace: &str) -> usize {
    if element.local_name() == "p" {
        return replace_in_paragraph(element, find, replace);
    }
    element
        .elements_mut()
        .map(|child| replace_in(child, find, replace))
        .sum()
}

/// A text may be cut in several runs. The first run it touches takes the
/// replacement, in its formatting, and the others lose their piece.
fn replace_in_paragraph(paragraph: &mut Element, find: &str, replace: &str) -> usize {
    let mut changed = 0;
    let mut kept = Vec::with_capacity(paragraph.children.len());
    let mut group = Vec::new();
    for node in std::mem::take(&mut paragraph.children) {
        match node {
            Node::Element(run) if run.local_name() == "r" => group.push(run),
            // What the file's writer put between two runs to be read by a human.
            Node::Text(blank) if blank.trim().is_empty() && !group.is_empty() => {}
            other => {
                changed += replace_in_runs(&mut group, find, replace, &mut kept);
                kept.push(other);
            }
        }
    }
    changed += replace_in_runs(&mut group, find, replace, &mut kept);
    paragraph.children = kept;
    changed
}

/// Replaces in runs that follow each other, and moves them to `out`.
fn replace_in_runs(
    group: &mut Vec<Element>,
    find: &str,
    replace: &str,
    out: &mut Vec<Node>,
) -> usize {
    let texts: Vec<String> = group.iter().map(run_text).collect();
    let whole = texts.concat();
    let found: Vec<usize> = whole.match_indices(find).map(|(start, _)| start).collect();
    let mut run_start = 0;
    for (run, old) in group.drain(..).zip(texts) {
        let run_end = run_start + old.len();
        let mut new = String::new();
        let mut cursor = run_start;
        for &start in &found {
            let end = start + find.len();
            if end <= run_start || start >= run_end {
                continue;
            }
            new.push_str(&whole[cursor..start.max(cursor)]);
            if start >= run_start {
                new.push_str(replace);
            }
            cursor = end.min(run_end);
        }
        if cursor == run_start {
            // Untouched: the run keeps every detail of its XML.
            out.push(Node::Element(run));
        } else {
            new.push_str(&whole[cursor..run_end]);
            push_lines(&run, &new, out);
        }
        run_start = run_end;
    }
    found.len()
}

/// Puts `run` in `out` with `text`, a line break in it as `a:br`; nothing when
/// the text is empty.
fn push_lines(run: &Element, text: &str, out: &mut Vec<Node>) {
    let formatting = run
        .elements()
        .find(|element| element.local_name() == "rPr")
        .cloned();
    let prefix = prefix_of(run, "r").to_owned();
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            let mut line_break = Element::new(&format!("{prefix}br"));
            line_break
                .children
                .extend(formatting.clone().map(Node::Element));
            out.push(Node::Element(line_break));
        }
        if !line.is_empty() {
            out.push(Node::Element(new_run(&prefix, formatting.clone(), line)));
        }
    }
}

/// Adds `text` at the end of the last paragraph of a shape's `txBody`; each
/// line after the first is a paragraph of its own that looks the same.
pub(super) fn append(body: &mut Element, text: &str) {
    let mut lines = text.split('\n');
    let last = body
        .children
        .iter_mut()
        .rev()
        .find_map(|child| match child {
            Node::Element(element) if element.local_name() == "p" => Some(element),
            _ => None,
        });
    let Some(last) = last else { return };
    append_line(last, lines.next().unwrap_or_default());
    let model = last.clone();
    for line in lines {
        let mut paragraph = Element::new(&model.name);
        for part in model.elements() {
            if matches!(part.local_name(), "pPr" | "endParaRPr") {
                paragraph.push(part.clone());
            }
        }
        let formatting = model
            .elements()
            .filter(|part| part.local_name() == "r")
            .last()
            .and_then(|run| run.elements().find(|part| part.local_name() == "rPr"))
            .cloned();
        push_run(&mut paragraph, formatting, line);
        body.push(paragraph);
    }
}

/// Adds `line` to the paragraph's last run, or a run of its own after a break
/// or in an empty paragraph.
fn append_line(paragraph: &mut Element, line: &str) {
    if line.is_empty() {
        return;
    }
    let last = paragraph
        .elements_mut()
        .filter(|part| part.local_name() != "endParaRPr")
        .last();
    if let Some(run) = last
        && run.local_name() == "r"
        && let Some(text) = run.elements_mut().find(|part| part.local_name() == "t")
    {
        // The new node owns its text, a slice of the text to append.
        text.children.push(Node::Text(line.to_owned()));
        return;
    }
    push_run(paragraph, None, line);
}

/// Adds a run before the paragraph's closing `a:endParaRPr`, which gives the
/// formatting of a text typed there.
fn push_run(paragraph: &mut Element, formatting: Option<Element>, line: &str) {
    if line.is_empty() {
        return;
    }
    let prefix = prefix_of(paragraph, "p").to_owned();
    let closing = paragraph.children.iter().position(
        |child| matches!(child, Node::Element(part) if part.local_name() == "endParaRPr"),
    );
    let typed = || match paragraph.children.get(closing?)? {
        Node::Element(closing) => Some(Element {
            name: format!("{prefix}rPr"),
            ..closing.clone()
        }),
        _ => None,
    };
    let run = new_run(&prefix, formatting.or_else(typed), line);
    let place = closing.unwrap_or(paragraph.children.len());
    paragraph.children.insert(place, Node::Element(run));
}

fn new_run(prefix: &str, formatting: Option<Element>, line: &str) -> Element {
    let mut text = Element::new(&format!("{prefix}t"));
    text.children.push(Node::Text(line.to_owned()));
    let mut run = Element::new(&format!("{prefix}r"));
    run.children.extend(formatting.map(Node::Element));
    run.push(text);
    run
}

/// The prefix the file's writer gave to the element, colon included.
fn prefix_of<'a>(element: &'a Element, local: &str) -> &'a str {
    element.name.strip_suffix(local).unwrap_or("a:")
}
