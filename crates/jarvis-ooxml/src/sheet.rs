//! What a workbook's reader needs: a cell's value as `calamine` reads it,
//! written as text, and whether the saved results may be old.

use calamine::{Data, ExcelDateTime};

use crate::xml::Element;

/// The seconds of a day: a spreadsheet counts its times in days.
const DAY: f64 = 86_400.0;

/// Whether the workbook of root `workbook` asks a spreadsheet to compute its
/// formulas when it opens it: the results it holds may then be old.
#[must_use]
pub fn awaits_calculation(workbook: &Element) -> bool {
    workbook
        .child("calcPr")
        .is_some_and(|calculation| calculation.flag("fullCalcOnLoad"))
}

/// A cell's value as text: numbers as stored, dates in ISO order.
#[must_use]
pub fn cell_text(value: &Data) -> String {
    match value {
        Data::Int(number) => number.to_string(),
        Data::Float(number) => number.to_string(),
        Data::String(text) | Data::DateTimeIso(text) | Data::DurationIso(text) => text.clone(),
        Data::Bool(true) => "TRUE".to_owned(),
        Data::Bool(false) => "FALSE".to_owned(),
        Data::DateTime(moment) => moment_text(moment),
        Data::Error(error) => error.to_string(),
        Data::Empty => String::new(),
    }
}

/// A date, a time or a duration, in ISO order whatever the cell's format.
fn moment_text(moment: &ExcelDateTime) -> String {
    let days = moment.as_f64();
    if moment.is_duration() {
        let seconds = (days * DAY).round();
        let sign = if seconds < 0.0 { "-" } else { "" };
        let seconds = seconds.abs();
        let (hours, rest) = ((seconds / 3_600.0).floor(), seconds % 3_600.0);
        return format!(
            "{sign}{hours}:{:02}:{:02}",
            (rest / 60.0).floor(),
            rest % 60.0
        );
    }
    let (year, month, day, hour, minute, second, _) = moment.to_ymd_hms_milli();
    if days < 1.0 {
        return format!("{hour:02}:{minute:02}:{second:02}");
    }
    let date = format!("{year:04}-{month:02}-{day:02}");
    if (hour, minute, second) == (0, 0, 0) {
        date
    } else {
        format!("{date} {hour:02}:{minute:02}:{second:02}")
    }
}

#[cfg(test)]
mod tests {
    use calamine::{ExcelDateTime, ExcelDateTimeType};

    use super::{Data, cell_text};

    #[test]
    fn a_date_a_time_and_a_duration_are_written_in_iso_order() {
        let moment = |days, kind| Data::DateTime(ExcelDateTime::new(days, kind, false));
        for (value, expected) in [
            (moment(46_381.0, ExcelDateTimeType::DateTime), "2026-12-25"),
            (moment(0.5, ExcelDateTimeType::DateTime), "12:00:00"),
            (moment(1.5, ExcelDateTimeType::TimeDelta), "36:00:00"),
            (Data::Bool(true), "TRUE"),
        ] {
            assert_eq!(cell_text(&value), expected);
        }
    }
}
