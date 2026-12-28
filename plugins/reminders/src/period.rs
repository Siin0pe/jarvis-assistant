//! The days a listing is about, counted here and never by the model, which
//! gives them as words: it counted a weekday wrong (JAR-660).

use jiff::ToSpan;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::error::RemindersError;
use crate::model::millis;
use crate::said::weekday;

/// From a first to a last day, both included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Period {
    pub(crate) first: Date,
    pub(crate) last: Date,
}

impl Period {
    /// The days from `from` to `to` said on `today`: `from` alone is one day,
    /// `to` alone starts today. Weekdays that go round today, « ce week-end »
    /// on a Sunday, start today. `None`, for every day, when neither is given,
    /// one cannot be read, or the last comes before the first: every reminder
    /// is then listed with its date, and none looks gone.
    pub(crate) fn said(from: Option<&str>, to: Option<&str>, today: Date) -> Option<Self> {
        from.or(to)?;
        let first = from.map_or(Some(today), |from| day(from, today, today))?;
        let weekdays = from
            .and_then(weekday::alone)
            .and(to.and_then(weekday::alone));
        if let (Some(_), Some(to)) = (weekdays, to) {
            let last = day(to, today, today)?;
            if last < first {
                return Some(Self { first: today, last });
            }
        }
        let last = to.map_or(Some(first), |to| day(to, today, first))?;
        (first <= last).then_some(Self { first, last })
    }

    /// Its instants in `zone`, an IANA name.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Invalid`] when `zone` is not one, and
    /// [`RemindersError::Time`] when a day is out of the clock's range.
    pub(crate) fn bounds(self, zone: &str) -> Result<Bounds, RemindersError> {
        let zone =
            TimeZone::get(zone).map_err(|error| RemindersError::Invalid(error.to_string()))?;
        let midnight = |day: Result<Date, jiff::Error>| {
            day.and_then(|day| day.at(0, 0, 0, 0).to_zoned_datetime(zone.clone()))
                .map_err(|error| RemindersError::Time(error.to_string()))
                .and_then(|at| millis(at.timestamp()))
        };
        Ok(Bounds {
            start_ms: midnight(Ok(self.first))?,
            end_ms: midnight(self.last.tomorrow())?,
        })
    }
}

/// The instants a period goes between, the end left out.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Bounds {
    pub(crate) start_ms: u64,
    pub(crate) end_ms: u64,
}

/// The day `said` on `today`; a weekday is the first one from `start` on.
fn day(said: &str, today: Date, start: Date) -> Option<Date> {
    let said = said.trim().to_lowercase();
    if said == "today" {
        return Some(today);
    }
    if said == "tomorrow" {
        return today.tomorrow().ok();
    }
    if let Some(ahead) = said.strip_prefix('+') {
        let ahead: u16 = ahead.parse().ok()?;
        return today.checked_add(i64::from(ahead).days()).ok();
    }
    if let Some(weekday) = weekday::alone(&said) {
        return start.yesterday().ok()?.nth_weekday(1, weekday).ok();
    }
    let date: Date = said.parse().ok()?;
    if date >= today {
        return Some(date);
    }
    // The model writes this year's 4 January at the end of December.
    date.checked_add(1.year())
        .ok()
        .filter(|date| *date >= today)
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::{Period, day, weekday};

    /// The period said on Sunday 27 December 2026.
    fn said(from: Option<&str>, to: Option<&str>) -> Option<Period> {
        Period::said(from, to, date(2026, 12, 27))
    }

    #[test]
    fn each_way_to_write_a_day_is_counted_from_today() {
        for (word, day) in [
            ("today", date(2026, 12, 27)),
            ("Tomorrow", date(2026, 12, 28)),
            ("+3", date(2026, 12, 30)),
            ("sunday", date(2026, 12, 27)),
            ("saturday", date(2027, 1, 2)),
            ("jeudi", date(2026, 12, 31)),
            ("2026-12-31", date(2026, 12, 31)),
            ("2026-01-04", date(2027, 1, 4)),
        ] {
            let one = Period {
                first: day,
                last: day,
            };
            assert_eq!(said(Some(word), None), Some(one), "{word}");
        }
    }

    #[test]
    fn several_days_go_forward() {
        for (from, to, first, last) in [
            (
                Some("today"),
                Some("+6"),
                date(2026, 12, 27),
                date(2027, 1, 2),
            ),
            (None, Some("friday"), date(2026, 12, 27), date(2027, 1, 1)),
            // This weekend, on its Sunday.
            (
                Some("saturday"),
                Some("sunday"),
                date(2026, 12, 27),
                date(2026, 12, 27),
            ),
            (
                Some("friday"),
                Some("monday"),
                date(2026, 12, 27),
                date(2026, 12, 28),
            ),
            (
                Some("monday"),
                Some("wednesday"),
                date(2026, 12, 28),
                date(2026, 12, 30),
            ),
        ] {
            assert_eq!(said(from, to), Some(Period { first, last }));
        }
        assert_eq!(said(None, None), None);
    }

    #[test]
    fn days_that_cannot_be_read_are_every_day() {
        for (from, to) in [
            (Some("demain"), None),
            (Some("+-1"), None),
            (Some(""), None),
            (Some("tomorrow"), Some("today")),
        ] {
            assert_eq!(said(from, to), None, "{from:?} {to:?}");
        }
    }

    #[test]
    fn a_weekday_is_within_the_week_for_every_day_of_two_years() {
        let mut today = date(2027, 1, 1);
        while today < date(2029, 1, 1) {
            for name in ["monday", "thursday", "sunday"] {
                let found = day(name, today, today).expect("a day");
                let ahead = (found - today).get_days();
                assert!((0..7).contains(&ahead), "{today} {name}: {found}");
                assert_eq!(Some(found.weekday()), weekday::alone(name));
            }
            today = today.tomorrow().expect("a day");
        }
    }
}
