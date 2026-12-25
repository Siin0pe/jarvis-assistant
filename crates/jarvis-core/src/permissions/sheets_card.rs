//! Cards for Google Sheets changes (ADR-0146): one sentence per tool
//! (`append_values`, `update_values`, `update_formulas`,
//! `batch_clear_values`), naming the spreadsheet from the title Google gave,
//! the range, and every cell written, one row of the table per line. A call
//! the card cannot show whole is refused.

use std::collections::HashMap;

use jarvis_protocol::{CONNECTION_OWNER_PREFIX, Lang, PlannedCall, ToolCall, ToolCallId};
use serde_json::{Map, Value};

/// The tool that reads a spreadsheet's title, which tells these calls apart
/// from another server's tools of the same names.
pub(super) const LOOKUP_TOOL: &str = "get_spreadsheet";

/// What a change tool writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    Append,
    Write,
    Formulas,
    Clear,
}

impl Change {
    fn of(tool: &str) -> Option<Self> {
        match tool {
            "append_values" => Some(Self::Append),
            "update_values" => Some(Self::Write),
            "update_formulas" => Some(Self::Formulas),
            "batch_clear_values" => Some(Self::Clear),
            _ => None,
        }
    }

    /// The arguments its card shows.
    const fn keys(self) -> &'static [&'static str] {
        match self {
            Self::Append | Self::Write => &["spreadsheetId", "range", "values"],
            Self::Formulas => &["spreadsheetId", "range", "formulas"],
            Self::Clear => &["spreadsheetId", "ranges"],
        }
    }
}

/// Why a Sheets change cannot run, `None` when its card can show all of it.
/// The two simple writes refuse an empty value and a formula, which would
/// empty a cell or call the internet without being asked each time.
pub(super) fn invalid_call(call: &ToolCall) -> Option<String> {
    let change = Change::of(&call.tool)?;
    let Some(arguments) = call.arguments.as_object() else {
        return Some(format!("{} arguments must be a JSON object", call.tool));
    };
    if let Some(extra) = arguments
        .keys()
        .find(|key| !change.keys().contains(&key.as_str()))
    {
        return Some(format!(
            "`{extra}` cannot be shown on the confirmation card for `{}`",
            call.tool
        ));
    }
    match change {
        Change::Clear => ranges(arguments).is_none().then(|| {
            "batch_clear_values needs `ranges`, a list of ranges such as [\"Sheet1!A2:C2\"]"
                .to_owned()
        }),
        Change::Append | Change::Write | Change::Formulas => {
            if range(arguments).is_none() {
                return Some(format!(
                    "{} needs `range`, such as \"Sheet1!A1\"",
                    call.tool
                ));
            }
            invalid_cells(change, arguments)
        }
    }
}

fn invalid_cells(change: Change, arguments: &Map<String, Value>) -> Option<String> {
    let key = if change == Change::Formulas {
        "formulas"
    } else {
        "values"
    };
    let Some(rows) = rows(arguments, key) else {
        return Some(format!(
            "`{key}` must be a list of rows, each a list of texts, numbers or booleans"
        ));
    };
    if change == Change::Formulas {
        return None;
    }
    rows.iter().copied().flatten().find_map(|cell| match cell {
        Value::Null => Some(EMPTY.to_owned()),
        Value::String(text) if text.trim().is_empty() => Some(EMPTY.to_owned()),
        Value::String(text) if is_formula(text) => Some(
            "nothing was written: a value here cannot be a formula. Use `update_formulas`"
                .to_owned(),
        ),
        _ => None,
    })
}

const EMPTY: &str = "nothing was written: an empty value is not allowed here. To empty cells, use \
     `batch_clear_values`";

/// Whether Sheets could read `text` as a formula: `=`, or a `+` or `-` before
/// a function call, which its interface accepts too.
fn is_formula(text: &str) -> bool {
    let text = text.trim_start();
    text.starts_with('=') || (text.starts_with(['+', '-']) && text.contains('('))
}

fn range(arguments: &Map<String, Value>) -> Option<&str> {
    text(arguments.get("range")?)
}

fn ranges(arguments: &Map<String, Value>) -> Option<Vec<&str>> {
    let ranges = arguments.get("ranges")?.as_array()?;
    (!ranges.is_empty())
        .then(|| ranges.iter().map(text).collect())
        .flatten()
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.trim().is_empty())
}

/// The rows of `key`: at least one, each with at least one cell a card shows.
fn rows<'a>(arguments: &'a Map<String, Value>, key: &str) -> Option<Vec<&'a [Value]>> {
    let rows = arguments.get(key)?.as_array()?;
    (!rows.is_empty())
        .then(|| rows.iter().map(shown_row).collect())
        .flatten()
}

fn shown_row(row: &Value) -> Option<&[Value]> {
    let cells = row.as_array()?;
    let readable = !cells.is_empty()
        && cells
            .iter()
            .all(|cell| !matches!(cell, Value::Array(_) | Value::Object(_)));
    readable.then_some(cells.as_slice())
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
        let Some(change) = Change::of(&planned.call.tool) else {
            continue;
        };
        let Some(arguments) = planned.call.arguments.as_object() else {
            continue;
        };
        let Some((title, detail)) = wording(change, name, arguments, lang) else {
            continue;
        };
        planned.value = detail;
        planned.call.summary = Some(title.clone());
        said.clone_from(&title);
        planned.summary = title;
    }
}

/// The card's sentence and the cells it writes, one row per line.
fn wording(
    change: Change,
    name: &str,
    arguments: &Map<String, Value>,
    lang: Lang,
) -> Option<(String, Option<String>)> {
    if change == Change::Clear {
        let ranges = ranges(arguments)?;
        let several = ranges.len() > 1;
        let ranges = ranges
            .into_iter()
            .map(one_line)
            .collect::<Vec<_>>()
            .join(", ");
        let title = match (lang, several) {
            (Lang::Fr, false) => format!("Vider des cellules de « {name} » (plage {ranges})"),
            (Lang::Fr, true) => format!("Vider des cellules de « {name} » (plages {ranges})"),
            (Lang::En, false) => format!("Clear cells of “{name}” (range {ranges})"),
            (Lang::En, true) => format!("Clear cells of “{name}” (ranges {ranges})"),
        };
        return Some((title, None));
    }
    let range = one_line(range(arguments)?);
    let key = if change == Change::Formulas {
        "formulas"
    } else {
        "values"
    };
    let rows = rows(arguments, key)?;
    let title = match (change, lang) {
        (Change::Append, Lang::Fr) if rows.len() == 1 => {
            format!("Ajouter une ligne à « {name} » (plage {range})")
        }
        (Change::Append, Lang::Fr) => {
            format!("Ajouter {} lignes à « {name} » (plage {range})", rows.len())
        }
        (Change::Append, Lang::En) if rows.len() == 1 => {
            format!("Add a row to “{name}” (range {range})")
        }
        (Change::Append, Lang::En) => {
            format!("Add {} rows to “{name}” (range {range})", rows.len())
        }
        (Change::Write, Lang::Fr) => format!("Écrire des cellules de « {name} » (plage {range})"),
        (Change::Write, Lang::En) => format!("Write cells of “{name}” (range {range})"),
        (Change::Formulas, lang) => {
            let one = matches!(rows.as_slice(), [[_]]);
            match (lang, one) {
                (Lang::Fr, true) => format!("Écrire une formule dans « {name} » (plage {range})"),
                (Lang::Fr, false) => {
                    format!("Écrire des formules dans « {name} » (plage {range})")
                }
                (Lang::En, true) => format!("Write a formula in “{name}” (range {range})"),
                (Lang::En, false) => format!("Write formulas in “{name}” (range {range})"),
            }
        }
        // Returned above.
        (Change::Clear, _) => return None,
    };
    let lines: Vec<String> = rows
        .iter()
        .map(|row| {
            let cells: Vec<String> = row.iter().map(|value| cell(value, lang)).collect();
            cells.join(" | ")
        })
        .collect();
    Some((title, Some(lines.join("\n"))))
}

/// A cell as the card shows it: a formula list may skip one (`null`) or empty
/// it (`""`).
fn cell(value: &Value, lang: Lang) -> String {
    match (value, lang) {
        (Value::Null, Lang::Fr) => "(inchangée)".to_owned(),
        (Value::Null, Lang::En) => "(unchanged)".to_owned(),
        (Value::String(text), Lang::Fr) if text.is_empty() => "(vide)".to_owned(),
        (Value::String(text), Lang::En) if text.is_empty() => "(empty)".to_owned(),
        (Value::String(text), _) => one_line(text),
        (other, _) => other.to_string(),
    }
}

/// `text` on one line, so that no cell passes for another row.
fn one_line(text: &str) -> String {
    text.chars()
        .map(|ch| match ch {
            '\n' | '\u{2028}' | '\u{2029}' => '⏎',
            ch if ch.is_control() => ' ',
            ch => ch,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{AlwaysOffer, Decision, PermissionReason, PluginId};
    use serde_json::json;

    use super::*;

    fn call(tool: &str, arguments: Value) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(format!("{CONNECTION_OWNER_PREFIX}sheets-1")),
            tool: tool.to_owned(),
            arguments,
            decision: Some(Decision::Ask),
            summary: None,
            label: None,
        }
    }

    fn worded(tool: &str, arguments: Value, lang: Lang) -> (String, Option<String>) {
        let mut calls = [PlannedCall {
            call: call(tool, arguments),
            summary: tool.to_owned(),
            read_only: false,
            reason: Some(PermissionReason::OnlineService),
            needs_validation: true,
            value: Some("raw".to_owned()),
            folder: None,
            always: AlwaysOffer::Tool,
        }];
        let mut said = ["Utiliser un outil".to_owned()];
        let objects = HashMap::from([(ToolCallId::new("c1"), "Dépenses".to_owned())]);
        word(&mut calls, &mut said, &objects, lang);
        let ([planned], [said]) = (calls, said);
        assert_eq!(planned.summary, said);
        assert!(!said.contains("raw-id"));
        (said, planned.value)
    }

    #[test]
    fn an_added_row_shows_the_spreadsheet_the_range_and_every_value() {
        let (said, value) = worded(
            "append_values",
            json!({
                "spreadsheetId": "raw-id",
                "range": "Feuille1!A1",
                "values": [["2026-03-01", "Café", 12, true]],
            }),
            Lang::Fr,
        );
        assert_eq!(said, "Ajouter une ligne à « Dépenses » (plage Feuille1!A1)");
        assert_eq!(value.as_deref(), Some("2026-03-01 | Café | 12 | true"));
    }

    #[test]
    fn every_row_is_shown_whole_on_its_own_line() {
        let (said, value) = worded(
            "append_values",
            json!({
                "spreadsheetId": "raw-id",
                "range": "A1",
                "values": [["Café", 2.5], ["Thé\nvert", "a, b"]],
            }),
            Lang::Fr,
        );
        assert_eq!(said, "Ajouter 2 lignes à « Dépenses » (plage A1)");
        assert_eq!(value.as_deref(), Some("Café | 2.5\nThé⏎vert | a, b"));
    }

    #[test]
    fn written_cells_formulas_and_cleared_ranges_have_their_own_sentence() {
        let (said, value) = worded(
            "update_values",
            json!({ "spreadsheetId": "raw-id", "range": "B2:C2", "values": [["a", "b"]] }),
            Lang::Fr,
        );
        assert_eq!(said, "Écrire des cellules de « Dépenses » (plage B2:C2)");
        assert_eq!(value.as_deref(), Some("a | b"));

        let (said, value) = worded(
            "update_formulas",
            json!({ "spreadsheetId": "raw-id", "range": "C1", "formulas": [["=SUM(A1:B1)"]] }),
            Lang::Fr,
        );
        assert_eq!(said, "Écrire une formule dans « Dépenses » (plage C1)");
        assert_eq!(value.as_deref(), Some("=SUM(A1:B1)"));

        let (said, value) = worded(
            "update_formulas",
            json!({ "spreadsheetId": "raw-id", "range": "C1:E1", "formulas": [["=A1", "", null]] }),
            Lang::En,
        );
        assert_eq!(said, "Write formulas in “Dépenses” (range C1:E1)");
        assert_eq!(value.as_deref(), Some("=A1 | (empty) | (unchanged)"));

        let (said, value) = worded(
            "batch_clear_values",
            json!({ "spreadsheetId": "raw-id", "ranges": ["A2:C2", "E1"] }),
            Lang::Fr,
        );
        assert_eq!(
            said,
            "Vider des cellules de « Dépenses » (plages A2:C2, E1)"
        );
        assert_eq!(value, None);
    }

    #[test]
    fn the_simple_writes_refuse_an_empty_value_and_a_formula() {
        for tool in ["append_values", "update_values"] {
            let refusal = |value: Value| {
                invalid_call(&call(
                    tool,
                    json!({ "spreadsheetId": "s", "range": "A1", "values": [["ok", value]] }),
                ))
            };
            for empty in [json!(""), json!("  "), json!(null)] {
                let reason = refusal(empty.clone()).expect("refused");
                assert!(reason.contains("batch_clear_values"), "{tool} {empty}");
            }
            for formula in [
                "=1+1",
                " =IMPORTDATA(\"https://example.com\")",
                "+IMPORTDATA(\"https://example.com\")",
                "-SUM(A1)",
            ] {
                let reason = refusal(json!(formula)).expect("refused");
                assert!(reason.contains("update_formulas"), "{tool} {formula}");
            }
            for text in [
                json!("-12"),
                json!("+33 6 12 34 56 78"),
                json!(0),
                json!(false),
            ] {
                assert_eq!(refusal(text), None);
            }
        }
    }

    #[test]
    fn what_the_card_cannot_show_is_refused() {
        for (tool, arguments) in [
            (
                "update_values",
                json!({ "range": "A1", "values": [[["nested"]]] }),
            ),
            (
                "update_values",
                json!({ "range": "A1", "values": [[{ "a": 1 }]] }),
            ),
            ("update_values", json!({ "range": "A1", "values": "a,b" })),
            ("update_values", json!({ "range": "A1", "values": [] })),
            ("update_values", json!({ "range": "A1", "values": [[]] })),
            ("update_values", json!({ "values": [["a"]] })),
            (
                "update_values",
                json!({ "range": "A1", "values": [["a"]], "valueInputOption": "RAW" }),
            ),
            (
                "update_formulas",
                json!({ "range": "A1", "formulas": [[["=1"]]] }),
            ),
            ("batch_clear_values", json!({ "ranges": [] })),
            ("batch_clear_values", json!({ "ranges": "A1" })),
            ("batch_clear_values", json!({ "ranges": [1] })),
        ] {
            assert!(
                invalid_call(&call(tool, arguments.clone())).is_some(),
                "{tool} {arguments}"
            );
        }
    }

    #[test]
    fn a_tool_whose_spreadsheet_was_not_named_is_left_as_it_was() {
        let mut calls = [PlannedCall {
            call: call("update_values", json!({ "range": "A1", "values": [["a"]] })),
            summary: "update_values".to_owned(),
            read_only: false,
            reason: Some(PermissionReason::OnlineService),
            needs_validation: true,
            value: None,
            folder: None,
            always: AlwaysOffer::Tool,
        }];
        let mut said = ["Utiliser un outil".to_owned()];
        word(&mut calls, &mut said, &HashMap::new(), Lang::Fr);
        assert_eq!(said, ["Utiliser un outil"]);
    }
}
