//! An API's figures put where a model reads them right: parallel lists as
//! rows, and a weekday beside each date. « Il va pleuvoir vendredi ? » was
//! answered with Sunday's figures, read from the wrong place of a list.

use jiff::civil::Date;
use serde_json::{Map, Value};

/// `value` with each object of parallel lists (`{"time": [a, b], "max":
/// [1, 2]}`) as a list of rows, and each date followed by its weekday.
pub(super) fn readable(value: Value) -> Value {
    match value {
        Value::Object(fields) => match row_count(&fields) {
            Some(count) => rows(&fields, count),
            None => fields
                .into_iter()
                .map(|(name, inner)| (name, readable(inner)))
                .collect(),
        },
        Value::Array(items) => items.into_iter().map(readable).collect(),
        Value::String(text) => Value::String(with_weekday(text)),
        other => other,
    }
}

/// How many rows `fields` hold when every one is a list of the same length:
/// at least two lists of two items.
fn row_count(fields: &Map<String, Value>) -> Option<usize> {
    let mut lists = fields.values().map(|field| field.as_array().map(Vec::len));
    let count = lists.next()??;
    (fields.len() > 1 && count > 1 && lists.all(|other| other == Some(count))).then_some(count)
}

fn rows(fields: &Map<String, Value>, count: usize) -> Value {
    (0..count)
        .map(|row| {
            fields
                .iter()
                .map(|(name, list)| (name.clone(), readable(list[row].clone())))
                .collect::<Value>()
        })
        .collect()
}

/// `2026-12-25` as `2026-12-25 (Friday)`; any other text as it is.
fn with_weekday(text: String) -> String {
    if text.len() != "2026-12-25".len() {
        return text;
    }
    match text.parse::<Date>() {
        Ok(date) => format!("{text} ({})", date.strftime("%A")),
        Err(_) => text,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::readable;

    #[test]
    fn a_forecast_is_read_day_by_day() {
        let forecast = json!({
            "daily": { "time": ["2026-12-25", "2026-12-26"], "rain": [0.03, 5.7] },
            "units": { "rain": "mm" }
        });
        assert_eq!(
            readable(forecast),
            json!({
                "daily": [
                    { "time": "2026-12-25 (Friday)", "rain": 0.03 },
                    { "time": "2026-12-26 (Saturday)", "rain": 5.7 }
                ],
                "units": { "rain": "mm" }
            })
        );
    }

    #[test]
    fn lists_that_are_not_parallel_stay_as_they_are() {
        for value in [
            json!({ "a": [1, 2], "b": [1] }),
            json!({ "a": [1, 2], "b": 3 }),
            json!({ "a": [1, 2] }),
            json!({ "a": [1], "b": [2] }),
            json!({ "code": "2026-99-99", "at": "2026-12-25T10:00" }),
            json!({}),
        ] {
            assert_eq!(readable(value.clone()), value);
        }
    }
}
