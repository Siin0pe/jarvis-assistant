//! The weekday of a date and the days to it, by the calendar of `jiff`: asked
//! to count them itself, the model was wrong every time.

use icu_calendar::{Date as CalendarDate, Gregorian, Iso};
use icu_datetime::{FixedCalendarDateTimeFormatter, fieldsets};
use icu_locale_core::Locale;
use jarvis_protocol::Lang;
use jiff::civil::Date;
use jiff::{Span, ZonedDateTime};
use jiff_icu::ConvertFrom as _;

use crate::error::SystemError;

/// A date in ISO 8601.
const WRITTEN: &str = "%Y-%m-%d";

/// The weekday of a date and the days to it from `from`. The date is `date`,
/// or `add` after `from`, both in ISO 8601 (`2027-07-14`; `P45D`, `-P2W`). A
/// date left out is today: the days since a date are asked with `from` alone.
///
/// # Errors
///
/// [`SystemError::DateOrAdd`] with both a date and a duration, and [`SystemError::BadDate`]
/// for what is neither a date nor a duration, or is past the calendar.
pub fn dates(
    date: Option<&str>,
    add: Option<&str>,
    from: Option<&str>,
) -> Result<String, SystemError> {
    let today = ZonedDateTime::now().date();
    let (first, said) = match from {
        Some(written) => (parsed(written)?, ""),
        None => (today, "today, "),
    };
    let asked = match (date, add) {
        (Some(date), None) => parsed(date)?,
        (None, Some(add)) => after(first, add)?,
        (None, None) => today,
        (Some(_), Some(_)) => return Err(SystemError::DateOrAdd),
    };
    let days = (asked - first).get_days();
    let gap = match days {
        0 => "the same day as".to_owned(),
        1 => "the day after".to_owned(),
        -1 => "the day before".to_owned(),
        2.. => format!("{days} days after"),
        ..-1 => format!("{} days before", days.unsigned_abs()),
    };
    Ok(format!(
        "{}: {gap} {said}{}.",
        told(asked),
        first.strftime(WRITTEN)
    ))
}

/// `date` with its weekday in each of Jarvis's languages, from CLDR: with the
/// English alone, the model now and then said another day in French. The first
/// date has no weekday: with two, the model mixed them up.
fn told(date: Date) -> String {
    let date = CalendarDate::<Iso>::convert_from(date).to_calendar(Gregorian);
    let in_each: Vec<String> = Lang::ALL
        .into_iter()
        .filter_map(|lang| {
            let locale: Locale = lang.code().parse().ok()?;
            let fields = fieldsets::YMDE::long();
            let words =
                FixedCalendarDateTimeFormatter::<Gregorian, _>::try_new((&locale).into(), fields)
                    .ok()?;
            Some(words.format(&date).to_string())
        })
        .collect();
    in_each.join(" = ")
}

fn parsed(written: &str) -> Result<Date, SystemError> {
    Date::strptime(WRITTEN, written).map_err(|_not_a_date| bad(written))
}

/// The date `written`, an ISO 8601 duration in days or longer, after `first`.
fn after(first: Date, written: &str) -> Result<Date, SystemError> {
    let iso = written.trim_start_matches(['-', '+']).starts_with('P');
    // Hours have no meaning from a date.
    if !iso || written.contains('T') {
        return Err(bad(written));
    }
    written
        .parse::<Span>()
        .and_then(|lasts| first.checked_add(lasts))
        .map_err(|_not_a_duration| bad(written))
}

fn bad(written: &str) -> SystemError {
    SystemError::BadDate(written.to_owned())
}

#[cfg(test)]
mod tests {
    use jiff::{ToSpan as _, ZonedDateTime};

    use super::{Lang, SystemError, WRITTEN, dates, told};

    #[test]
    fn a_date_gives_its_weekday_and_the_days_to_it() {
        for (from, date, written, gap) in [
            (
                "2027-01-01",
                "2027-07-14",
                "mercredi 14 juillet 2027",
                ": 194 days after 2027-01-01.",
            ),
            // Over the 29 February of a leap year, and over none.
            (
                "2028-02-28",
                "2028-03-01",
                "mercredi 1 mars 2028",
                ": 2 days after 2028-02-28.",
            ),
            (
                "2027-02-28",
                "2027-03-01",
                "lundi 1 mars 2027",
                ": the day after 2027-02-28.",
            ),
            (
                "2026-12-25",
                "2027-01-02",
                "samedi 2 janvier 2027",
                ": 8 days after 2026-12-25.",
            ),
            (
                "2027-01-02",
                "2026-12-25",
                "vendredi 25 décembre 2026",
                ": 8 days before 2027-01-02.",
            ),
            (
                "2027-01-02",
                "2027-01-02",
                "samedi 2 janvier 2027",
                ": the same day as 2027-01-02.",
            ),
        ] {
            let given = dates(Some(date), None, Some(from)).expect(date);
            assert!(given.contains(written) && given.ends_with(gap), "{given}");
        }
    }

    #[test]
    fn a_date_is_written_in_every_language() {
        let written = told("2027-07-14".parse().expect("a date"));
        assert!(written.contains("Wednesday, July 14, 2027"), "{written}");
        assert_eq!(written.split(" = ").count(), Lang::ALL.len());
    }

    #[test]
    fn a_duration_is_added_by_the_calendar() {
        for (from, add, said) in [
            ("2027-01-02", "P45D", "Tuesday, February 16, 2027"),
            ("2027-01-02", "P2W", "Saturday, January 16, 2027"),
            ("2027-01-02", "-P1M", "Wednesday, December 2, 2026"),
            // The last day of a shorter month.
            ("2028-01-31", "P1M", "Tuesday, February 29, 2028"),
        ] {
            let given = dates(None, Some(add), Some(from)).expect(add);
            assert!(given.contains(said), "{given}");
        }
    }

    #[test]
    fn with_a_first_date_alone_the_other_is_today() {
        let yesterday = ZonedDateTime::now().date() - 1.day();
        let given = dates(None, None, Some(&yesterday.to_string())).expect("today");
        // Midnight may pass between the two readings.
        let gaps = ["the day after", "2 days after"];
        assert!(
            gaps.iter()
                .any(|gap| given.ends_with(&format!(": {gap} {yesterday}."))),
            "{given}"
        );
    }

    #[test]
    fn with_no_first_date_it_is_today() {
        let today = ZonedDateTime::now().date();
        let given = dates(None, Some("P2D"), None).expect("a date");
        // Midnight may pass between the two readings.
        assert!(
            [today, today + 1.day()]
                .iter()
                .any(|day| given.ends_with(&format!("after today, {}.", day.strftime(WRITTEN)))),
            "{given}"
        );
    }

    #[test]
    fn what_is_no_date_or_no_duration_is_refused() {
        for date in ["14/07/2027", "2027-02-29", "2027-07-14T10:00", "P45D", ""] {
            for refused in [
                dates(Some(date), None, Some("2027-01-02")),
                dates(Some("2027-01-02"), None, Some(date)),
            ] {
                assert!(matches!(refused, Err(SystemError::BadDate(_))), "{date}");
            }
        }
        for add in [
            "PT26H",
            "P1DT2H",
            "P",
            "45 days",
            "P99999999D",
            "2027-07-14",
        ] {
            let refused = dates(None, Some(add), None);
            assert!(matches!(refused, Err(SystemError::BadDate(_))), "{add}");
        }
    }

    #[test]
    fn a_date_and_a_duration_are_not_taken_together() {
        let refused = dates(Some("2027-07-14"), Some("P45D"), None);
        assert!(matches!(refused, Err(SystemError::DateOrAdd)));
    }
}
