//! Cards for Google Sheets changes (ADR-0146): one sentence per tool
//! (`append_values`, `update_values`, `update_formulas`,
//! `batch_clear_values`), naming the spreadsheet from the title Google gave,
//! the range, and every cell written, one row of the table per line. A call
//! the card cannot show whole is refused.

use std::collections::HashMap;

use icu_properties::CodePointSetData;
use icu_properties::props::DefaultIgnorableCodePoint;
use jarvis_protocol::connection::{reorders_text, sheets};
use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PlannedCall, ToolCall, ToolCallId};
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Number, Value};

/// The tool that reads a spreadsheet's title, which tells these calls apart
/// from another server's tools of the same names.
pub(super) const LOOKUP_TOOL: &str = sheets::GET_SPREADSHEET;

/// A cell as the model sent it; a list or an object is not one.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Cell {
    Skipped(()),
    Bool(bool),
    Number(Number),
    Text(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ValuesArguments {
    #[serde(rename = "spreadsheetId", default)]
    _spreadsheet: IgnoredAny,
    range: String,
    values: Vec<Vec<Cell>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FormulasArguments {
    #[serde(rename = "spreadsheetId", default)]
    _spreadsheet: IgnoredAny,
    range: String,
    formulas: Vec<Vec<Cell>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ClearArguments {
    #[serde(rename = "spreadsheetId", default)]
    _spreadsheet: IgnoredAny,
    ranges: Vec<String>,
}

/// A change the card can show whole.
enum Change {
    Append { range: String, rows: Vec<Vec<Cell>> },
    Write { range: String, rows: Vec<Vec<Cell>> },
    Formulas { range: String, rows: Vec<Vec<Cell>> },
    Clear { ranges: Vec<String> },
}

/// `call` as a Sheets change, or why it cannot run; `None` for another tool.
/// The two simple writes refuse an empty value and a formula, which would
/// empty a cell or call the internet without being asked each time.
fn parse(call: &ToolCall) -> Option<Result<Change, String>> {
    let arguments = &call.arguments;
    let change = match call.tool.as_str() {
        sheets::APPEND_VALUES => {
            simple(arguments).map(|(range, rows)| Change::Append { range, rows })
        }
        sheets::UPDATE_VALUES => {
            simple(arguments).map(|(range, rows)| Change::Write { range, rows })
        }
        sheets::UPDATE_FORMULAS => {
            formulas(arguments).map(|(range, rows)| Change::Formulas { range, rows })
        }
        sheets::BATCH_CLEAR_VALUES => ClearArguments::deserialize(arguments)
            .map_err(|err| err.to_string())
            .and_then(|read| {
                if read.ranges.is_empty() {
                    return Err("`ranges` needs at least one range".to_owned());
                }
                read.ranges
                    .iter()
                    .try_for_each(|range| check_range(range))?;
                Ok(Change::Clear {
                    ranges: read.ranges,
                })
            }),
        _ => return None,
    };
    Some(change.map_err(|reason| format!("nothing was done by `{}`: {reason}", call.tool)))
}

/// Why a Sheets change cannot run, `None` when its card can show all of it.
pub(super) fn invalid_call(call: &ToolCall) -> Option<String> {
    parse(call)?.err()
}

/// The range and rows of a write that takes values only.
fn simple(arguments: &Value) -> Result<(String, Vec<Vec<Cell>>), String> {
    let read = ValuesArguments::deserialize(arguments).map_err(|err| err.to_string())?;
    let (range, rows) = table(read.range, read.values)?;
    for cell in rows.iter().flatten() {
        match cell {
            Cell::Skipped(()) => return Err(EMPTY.to_owned()),
            Cell::Text(text) if is_blank(text) => return Err(EMPTY.to_owned()),
            Cell::Text(text) if is_formula(text) => return Err(FORMULA.to_owned()),
            Cell::Text(_) | Cell::Bool(_) | Cell::Number(_) => {}
        }
    }
    Ok((range, rows))
}

/// The range and rows of a write of formulas. A text that is no formula is
/// refused: written, it could read on the card as a cell left alone.
fn formulas(arguments: &Value) -> Result<(String, Vec<Vec<Cell>>), String> {
    let read = FormulasArguments::deserialize(arguments).map_err(|err| err.to_string())?;
    let (range, rows) = table(read.range, read.formulas)?;
    let plain = |cell: &Cell| matches!(cell, Cell::Text(text) if !text.is_empty() && !text.starts_with('='));
    if rows.iter().flatten().any(plain) {
        return Err(
            "a formula starts with `=`. Write other values with `update_values`".to_owned(),
        );
    }
    Ok((range, rows))
}

const EMPTY: &str = "an empty value is not allowed here. To empty cells, use `batch_clear_values`";

const FORMULA: &str = "a value here cannot be read as a formula: a text that starts with `=`, or \
     with `+` or `-` and holds letters. Write a text without that sign, or a formula with \
     `update_formulas`";

fn table(range: String, rows: Vec<Vec<Cell>>) -> Result<(String, Vec<Vec<Cell>>), String> {
    check_range(&range)?;
    if rows.is_empty() || rows.iter().any(Vec::is_empty) {
        return Err("each row needs at least one cell".to_owned());
    }
    for cell in rows.iter().flatten() {
        if let Cell::Text(text) = cell {
            check_shown(text)?;
        }
    }
    Ok((range, rows))
}

fn check_range(range: &str) -> Result<(), String> {
    if range.trim().is_empty() {
        return Err("a range is empty; write one such as \"Sheet1!A1\"".to_owned());
    }
    check_shown(range)
}

/// Refuses the characters the card cannot show: those that reorder a line,
/// and the invisible ones, which would be written without being read. The
/// joiners and variation selectors that emoji are made of pass.
fn check_shown(text: &str) -> Result<(), String> {
    let unshown = |ch| {
        reorders_text(ch)
            || (is_invisible(ch)
                && !matches!(ch, '\u{200c}' | '\u{200d}' | '\u{fe00}'..='\u{fe0f}'))
    };
    if text.chars().any(unshown) {
        return Err(
            "a text holds invisible characters, or some that change the reading order, which the \
             card cannot show"
                .to_owned(),
        );
    }
    Ok(())
}

/// Unicode's `Default_Ignorable_Code_Point`: drawn as nothing.
fn is_invisible(ch: char) -> bool {
    CodePointSetData::new::<DefaultIgnorableCodePoint>().contains(ch)
}

/// Whether `text` would leave its cell looking empty. A leading apostrophe is
/// how a sheet is told that what follows is text.
fn is_blank(text: &str) -> bool {
    let text = text.trim();
    text.strip_prefix('\'')
        .unwrap_or(text)
        .chars()
        .all(|ch| ch.is_whitespace() || is_invisible(ch))
}

/// Whether Sheets could read `text` as a formula: `=`, or a `+` or `-` before
/// letters, which may name a cell, a range or a function. A signed number or
/// phone number holds none.
fn is_formula(text: &str) -> bool {
    let text = text.trim_start();
    text.starts_with('=') || (text.starts_with(['+', '-']) && text.chars().any(char::is_alphabetic))
}

/// Rewrites each Sheets change of `calls` whose spreadsheet Google named in
/// `objects`, and its spoken sentence in `said` (same order).
pub(super) fn word(
    calls: &mut [PlannedCall],
    said: &mut [String],
    objects: &HashMap<ToolCallId, String>,
    lang: Lang,
) {
    for (planned, said) in calls.iter_mut().zip(said) {
        if !planned
            .call
            .plugin_id
            .as_str()
            .starts_with(CONNECTION_OWNER_PREFIX)
        {
            continue;
        }
        let Some(name) = objects.get(&planned.call.id) else {
            continue;
        };
        let Some(Ok(change)) = parse(&planned.call) else {
            continue;
        };
        let (title, detail) = wording(&change, name, lang);
        planned.value = detail;
        planned.call.summary = Some(title.clone());
        said.clone_from(&title);
        planned.summary = title;
    }
}

/// The card's sentence and the cells it writes, one row per line.
fn wording(change: &Change, name: &str, lang: Lang) -> (String, Option<String>) {
    let (title, rows) = match change {
        Change::Clear { ranges } => {
            let listed = ranges
                .iter()
                .map(|range| one_line(range))
                .collect::<Vec<_>>()
                .join(", ");
            let title = match (lang, ranges.len() > 1) {
                (Lang::Fr, false) => format!("Vider des cellules de « {name} » (plage {listed})"),
                (Lang::Fr, true) => format!("Vider des cellules de « {name} » (plages {listed})"),
                (Lang::En, false) => format!("Clear cells of “{name}” (range {listed})"),
                (Lang::En, true) => format!("Clear cells of “{name}” (ranges {listed})"),
            };
            return (title, None);
        }
        Change::Append { range, rows } => {
            let range = one_line(range);
            let title = match (lang, rows.len()) {
                (Lang::Fr, 1) => format!("Ajouter une ligne à « {name} » (plage {range})"),
                (Lang::Fr, n) => format!("Ajouter {n} lignes à « {name} » (plage {range})"),
                (Lang::En, 1) => format!("Add a row to “{name}” (range {range})"),
                (Lang::En, n) => format!("Add {n} rows to “{name}” (range {range})"),
            };
            (title, rows)
        }
        Change::Write { range, rows } => {
            let range = one_line(range);
            let title = match lang {
                Lang::Fr => format!("Écrire des cellules de « {name} » (plage {range})"),
                Lang::En => format!("Write cells of “{name}” (range {range})"),
            };
            (title, rows)
        }
        Change::Formulas { range, rows } => {
            let range = one_line(range);
            let title = match (lang, matches!(rows.as_slice(), [row] if row.len() == 1)) {
                (Lang::Fr, true) => format!("Écrire une formule dans « {name} » (plage {range})"),
                (Lang::Fr, false) => {
                    format!("Écrire des formules dans « {name} » (plage {range})")
                }
                (Lang::En, true) => format!("Write a formula in “{name}” (range {range})"),
                (Lang::En, false) => format!("Write formulas in “{name}” (range {range})"),
            };
            (title, rows)
        }
    };
    let lines: Vec<String> = rows
        .iter()
        .map(|row| {
            let cells: Vec<String> = row.iter().map(|value| shown(value, lang)).collect();
            cells.join(" | ")
        })
        .collect();
    (title, Some(lines.join("\n")))
}

/// A cell as the card shows it: a formula list may skip one (`null`) or empty
/// it (`""`). A `|` of its own is escaped, so it does not pass for two cells.
fn shown(cell: &Cell, lang: Lang) -> String {
    match (cell, lang) {
        (Cell::Skipped(()), Lang::Fr) => "(inchangée)".to_owned(),
        (Cell::Skipped(()), Lang::En) => "(unchanged)".to_owned(),
        (Cell::Text(text), Lang::Fr) if text.is_empty() => "(vide)".to_owned(),
        (Cell::Text(text), Lang::En) if text.is_empty() => "(empty)".to_owned(),
        (Cell::Text(text), _) => one_line(text).replace('|', "\\|"),
        (Cell::Bool(value), _) => value.to_string(),
        (Cell::Number(value), _) => value.to_string(),
    }
}

/// `text` on one line, so that no cell passes for another row: line breaks
/// are marked, and so are repeated spaces, which would wrap the card's line.
fn one_line(text: &str) -> String {
    let mut after_space = false;
    text.chars()
        .map(|ch| {
            let ch = match ch {
                '\n' | '\u{2028}' | '\u{2029}' => '⏎',
                ch if ch.is_control() || ch.is_whitespace() => ' ',
                ch => ch,
            };
            let repeated = ch == ' ' && after_space;
            after_space = ch == ' ';
            if repeated { '␣' } else { ch }
        })
        .collect()
}

#[cfg(test)]
mod tests;
