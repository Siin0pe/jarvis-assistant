//! Free time: the periods of the working hours that no event covers, long
//! enough for what the user wants to place.

use jiff::civil::{Time, Weekday};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};

use crate::error::AgendaError;

/// The most free periods one search gives.
pub(crate) const MAX_SLOTS: usize = 20;

/// The longest period searched: 62 days, two months.
const MAX_SPAN: SignedDuration = SignedDuration::from_hours(62 * 24);

/// The day's working hours when the call names none: 08:00 to 17:00,
/// Outlook's default work hours; proposed.
pub(crate) const DAY_START: Time = Time::constant(8, 0, 0, 0);
/// See [`DAY_START`].
pub(crate) const DAY_END: Time = Time::constant(17, 0, 0, 0);

/// What a search looks for.
#[derive(Debug, Clone)]
pub(crate) struct Search {
    /// The start of the period searched.
    pub(crate) from: Timestamp,
    /// Its end.
    pub(crate) until: Timestamp,
    /// The length a free period must have at least.
    pub(crate) length: SignedDuration,
    /// The working hours, each day.
    pub(crate) day: (Time, Time),
    /// Whether Saturday and Sunday count.
    pub(crate) weekends: bool,
    /// The zone the hours are read on.
    pub(crate) zone: TimeZone,
}

/// The free periods of `search`, in order, at most [`MAX_SLOTS`], given the
/// busy periods `busy` (in any order).
///
/// # Errors
///
/// [`AgendaError::Invalid`] for an empty or too long period, working hours
/// that end before they start, or a length that does not fit in a day.
pub(crate) fn free(
    search: &Search,
    busy: &[(Timestamp, Timestamp)],
) -> Result<Vec<(Timestamp, Timestamp)>, AgendaError> {
    let (day_start, day_end) = search.day;
    if search.until <= search.from {
        return Err(AgendaError::Invalid(
            "the period must end after it starts".into(),
        ));
    }
    if search.until.duration_since(search.from) > MAX_SPAN {
        return Err(AgendaError::Invalid(
            "search at most two months at once".into(),
        ));
    }
    if day_end <= day_start {
        return Err(AgendaError::Invalid(
            "the working day must end after it starts".into(),
        ));
    }
    if search.length <= SignedDuration::ZERO || search.length > day_end.duration_since(day_start) {
        return Err(AgendaError::Invalid(
            "the length must be more than zero and fit in the working day".into(),
        ));
    }
    let mut busy: Vec<(Timestamp, Timestamp)> = busy.to_vec();
    busy.sort_unstable();
    let mut slots = Vec::new();
    let mut date = search.from.to_zoned_datetime(search.zone.clone()).date();
    let last = search.until.to_zoned_datetime(search.zone.clone()).date();
    while date <= last && slots.len() < MAX_SLOTS {
        let weekend = matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday);
        if search.weekends || !weekend {
            let open = date
                .to_datetime(day_start)
                .to_zoned_datetime(search.zone.clone());
            let close = date
                .to_datetime(day_end)
                .to_zoned_datetime(search.zone.clone());
            if let (Ok(open), Ok(close)) = (open, close) {
                let start = open.timestamp().max(search.from);
                let end = close.timestamp().min(search.until);
                gaps(start, end, &busy, search.length, &mut slots);
            }
        }
        let Ok(next) = date.tomorrow() else { break };
        date = next;
    }
    slots.truncate(MAX_SLOTS);
    Ok(slots)
}

/// Pushes the gaps of `[start, end)` that `busy`, sorted, leaves, each at
/// least `length` long.
fn gaps(
    start: Timestamp,
    end: Timestamp,
    busy: &[(Timestamp, Timestamp)],
    length: SignedDuration,
    slots: &mut Vec<(Timestamp, Timestamp)>,
) {
    let mut cursor = start;
    for &(busy_start, busy_end) in busy {
        if busy_end <= cursor {
            continue;
        }
        if busy_start >= end {
            break;
        }
        if busy_start > cursor && busy_start.duration_since(cursor) >= length {
            slots.push((cursor, busy_start));
        }
        cursor = cursor.max(busy_end);
        if cursor >= end {
            return;
        }
    }
    if end > cursor && end.duration_since(cursor) >= length {
        slots.push((cursor, end));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn search(from: &str, until: &str, minutes: i64) -> Search {
        Search {
            from: at(from),
            until: at(until),
            length: SignedDuration::from_mins(minutes),
            day: (DAY_START, DAY_END),
            weekends: false,
            zone: TimeZone::UTC,
        }
    }

    #[test]
    fn the_free_periods_lie_between_the_events_inside_the_working_hours() {
        // Thursday 2026-12-10.
        let busy = [
            (at("2026-12-10T09:00:00Z"), at("2026-12-10T10:00:00Z")),
            (at("2026-12-10T09:30:00Z"), at("2026-12-10T11:00:00Z")),
            (at("2026-12-10T12:00:00Z"), at("2026-12-10T12:20:00Z")),
            (at("2026-12-10T16:00:00Z"), at("2026-12-10T19:00:00Z")),
        ];
        let found = free(
            &search("2026-12-10T00:00:00Z", "2026-12-11T00:00:00Z", 30),
            &busy,
        )
        .unwrap();
        assert_eq!(
            found,
            [
                (at("2026-12-10T08:00:00Z"), at("2026-12-10T09:00:00Z")),
                (at("2026-12-10T11:00:00Z"), at("2026-12-10T12:00:00Z")),
                (at("2026-12-10T12:20:00Z"), at("2026-12-10T16:00:00Z")),
            ]
        );
    }

    #[test]
    fn a_gap_shorter_than_the_length_and_the_weekend_are_left_out() {
        let busy = [(at("2026-12-11T08:20:00Z"), at("2026-12-11T17:00:00Z"))];
        // Friday 11 to Sunday 13: Friday keeps 20 minutes only.
        let found = free(
            &search("2026-12-11T00:00:00Z", "2026-12-14T00:00:00Z", 30),
            &busy,
        )
        .unwrap();
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn the_search_starts_when_it_is_asked_to() {
        let found = free(
            &search("2026-12-10T15:10:00Z", "2026-12-10T23:00:00Z", 30),
            &[],
        )
        .unwrap();
        assert_eq!(
            found,
            [(at("2026-12-10T15:10:00Z"), at("2026-12-10T17:00:00Z"))]
        );
    }

    #[test]
    fn an_empty_or_long_period_or_a_length_past_the_day_is_refused() {
        assert!(
            free(
                &search("2026-12-10T00:00:00Z", "2026-12-10T00:00:00Z", 30),
                &[]
            )
            .is_err()
        );
        assert!(
            free(
                &search("2026-12-10T00:00:00Z", "2027-03-10T00:00:00Z", 30),
                &[]
            )
            .is_err()
        );
        assert!(
            free(
                &search("2026-12-10T00:00:00Z", "2026-12-11T00:00:00Z", 600),
                &[]
            )
            .is_err()
        );
    }
}
