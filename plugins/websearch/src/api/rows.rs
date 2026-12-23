//! An API's figures put where a model reads them right: parallel lists as
//! rows, and beside each date its weekday, and « today » or « tomorrow ».
//! « Il va pleuvoir vendredi ? » was answered with Sunday's figures, read
//! from the wrong place of a list, and today's were given as tomorrow's.

use jiff::civil::Date;
use serde_json::{Map, Value};

/// `value` with each object of parallel lists (`{"time": [a, b], "max":
/// [1, 2]}`) as a list of rows, and each date followed by its weekday,
/// `today` being the local date.
pub(super) fn readable(value: Value, today: Date) -> Value {
    match value {
        Value::Object(fields) => match row_count(&fields) {
            Some(count) => rows(&fields, count, today),
            None => fields
                .into_iter()
                .map(|(name, inner)| (name, readable(inner, today)))
                .collect(),
        },
        Value::Array(items) => items
            .into_iter()
            .map(|item| readable(item, today))
            .collect(),
        Value::String(text) => Value::String(with_day(text, today)),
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

fn rows(fields: &Map<String, Value>, count: usize, today: Date) -> Value {
    (0..count)
        .map(|row| {
            fields
                .iter()
                .map(|(name, list)| (name.clone(), readable(list[row].clone(), today)))
                .collect::<Value>()
        })
        .collect()
}

/// `2026-12-25` as `2026-12-25 (Friday)`, or `(Friday, tomorrow)`, a date and time the same way; any
/// other text as it is. « Mis à jour le mercredi 21 décembre » was said of a
/// Monday, whose date and time came without its day.
fn with_day(text: String, today: Date) -> String {
    let day = match text.split_once(['T', ' ']) {
        Some((day, time)) if time.starts_with(|first: char| first.is_ascii_digit()) => day,
        Some(_) => return text,
        None => &text,
    };
    if day.len() != "2026-12-25".len() {
        return text;
    }
    let Ok(date) = day.parse::<Date>() else {
        return text;
    };
    let relative = if date == today {
        ", today"
    } else if today.tomorrow().is_ok_and(|tomorrow| date == tomorrow) {
        ", tomorrow"
    } else {
        ""
    };
    format!("{text} ({}{relative})", date.strftime("%A"))
}

#[cfg(test)]
mod tests {
    use jiff::civil::{Date, date};
    use serde_json::json;

    use super::readable;

    const TODAY: Date = date(2026, 12, 23);

    #[test]
    fn a_forecast_is_read_day_by_day() {
        let forecast = json!({
            "daily": { "time": ["2026-12-25", "2026-12-26"], "rain": [0.03, 5.7] },
            "units": { "rain": "mm" }
        });
        assert_eq!(
            readable(forecast, TODAY),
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
            json!({ "code": "2026-99-99", "at": "2026-99-99T10:00" }),
            json!({ "title": "2026-12-25 Noël", "zone": "Europe/Paris" }),
            json!({}),
        ] {
            assert_eq!(readable(value.clone(), TODAY), value);
        }
    }

    #[test]
    fn a_date_with_a_time_has_its_weekday_too() {
        for at in [
            "2026-12-21T08:30",
            "2026-12-21 08:30:00",
            "2026-12-21T08:30:00+00:00",
        ] {
            assert_eq!(readable(json!(at), TODAY), json!(format!("{at} (Monday)")));
        }
    }

    #[test]
    fn today_and_tomorrow_are_named() {
        for (at, read) in [
            ("2026-12-22", "2026-12-22 (Tuesday)"),
            ("2026-12-23T00:30", "2026-12-23T00:30 (Wednesday, today)"),
            ("2026-12-24", "2026-12-24 (Thursday, tomorrow)"),
            ("2026-12-25", "2026-12-25 (Friday)"),
        ] {
            assert_eq!(readable(json!(at), TODAY), json!(read));
        }
    }
}
