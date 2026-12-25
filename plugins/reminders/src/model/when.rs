//! When a reminder falls due: the local date and time the model wrote, and
//! the next occurrence of each repeat (`jiff`).

use jiff::Timestamp;
use jiff::civil::{Date, DateTime, Weekday};
use jiff::tz::TimeZone;

use crate::error::RemindersError;

/// Parses a local date and time the model wrote: `2026-12-10T09:00`,
/// `2026-12-10 09:00`, `2026-12-10`, or a zoned form whose offset is
/// dropped, the reminder keeping the wall time.
///
/// # Errors
///
/// [`RemindersError::Invalid`] when no form matches.
pub(crate) fn parse_at(text: &str) -> Result<DateTime, RemindersError> {
    let text = text.trim();
    if let Ok(datetime) = text.parse::<DateTime>() {
        return Ok(datetime);
    }
    if let Ok(date) = text.parse::<Date>() {
        return Ok(date.at(0, 0, 0, 0));
    }
    if let Ok(zoned) = text.parse::<jiff::ZonedDateTime>() {
        return Ok(zoned.datetime());
    }
    for format in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"] {
        if let Ok(datetime) = DateTime::strptime(format, text) {
            return Ok(datetime);
        }
    }
    Err(RemindersError::Invalid(format!(
        "{text:?} is not a local date and time like 2026-12-10T09:00"
    )))
}

/// The system's IANA time zone.
///
/// # Errors
///
/// [`RemindersError::NoTimeZone`] when the system reports none or one without
/// an IANA name.
pub(crate) fn system_zone() -> Result<String, RemindersError> {
    let zone =
        TimeZone::try_system().map_err(|error| RemindersError::NoTimeZone(error.to_string()))?;
    zone.iana_name()
        .map(str::to_owned)
        .ok_or_else(|| RemindersError::NoTimeZone("it has no IANA name".into()))
}

/// The instant of `datetime` in `zone`, in milliseconds since the Unix epoch.
/// A local time the zone skips moves forward, as `jiff` resolves a gap.
pub(super) fn at(datetime: DateTime, zone: &TimeZone) -> Result<u64, RemindersError> {
    millis(
        datetime
            .to_zoned_datetime(zone.clone())
            .map_err(jiff_error)?
            .timestamp(),
    )
}

/// The local date and time of `ms` since the Unix epoch, in `zone`.
///
/// # Errors
///
/// [`RemindersError::Invalid`] when `zone` is not an IANA time zone, or
/// [`RemindersError::Time`] when `ms` is out of the clock's range.
pub(crate) fn local(ms: u64, zone: &str) -> Result<jiff::ZonedDateTime, RemindersError> {
    let zone = TimeZone::get(zone).map_err(|error| RemindersError::Invalid(error.to_string()))?;
    Ok(timestamp(ms)?.to_zoned_datetime(zone))
}

/// `date` at `time`, or the next day, whichever comes after `after`.
pub(super) fn at_or_after(
    date: Date,
    time: jiff::civil::Time,
    zone: &TimeZone,
    after: Timestamp,
) -> Result<u64, RemindersError> {
    let candidate = at(date.at(time.hour(), time.minute(), time.second(), 0), zone)?;
    if candidate > millis(after)? {
        return Ok(candidate);
    }
    at(
        date.tomorrow()
            .map_err(jiff_error)?
            .at(time.hour(), time.minute(), time.second(), 0),
        zone,
    )
}

/// The first weekday at `time` on or after `date`; `days` empty means Monday
/// to Friday.
pub(super) fn weekday_at_or_after(
    date: Date,
    days: Option<&[Weekday]>,
    time: jiff::civil::Time,
    zone: &TimeZone,
    after: Timestamp,
) -> Result<u64, RemindersError> {
    let selected = |day: Weekday| match days {
        None => !matches!(day, Weekday::Saturday | Weekday::Sunday),
        Some(days) => days.contains(&day),
    };
    let mut candidate = date;
    for _ in 0..8 {
        if selected(candidate.weekday()) {
            let start = at(
                candidate.at(time.hour(), time.minute(), time.second(), 0),
                zone,
            )?;
            if start > millis(after)? {
                return Ok(start);
            }
        }
        candidate = candidate.tomorrow().map_err(jiff_error)?;
    }
    Err(RemindersError::Time(
        "no weekday could be found in the next week".into(),
    ))
}

/// The first `day` of a month at `time` after `after`, the month's last day
/// when it is shorter.
pub(super) fn monthly_at_or_after(
    date: Date,
    day: i8,
    time: jiff::civil::Time,
    zone: &TimeZone,
    after: Timestamp,
) -> Result<u64, RemindersError> {
    let mut year = date.year();
    let mut month = date.month();
    for _ in 0..14 {
        let candidate = clamped_date(year, month, day)?;
        let start = at(
            candidate.at(time.hour(), time.minute(), time.second(), 0),
            zone,
        )?;
        if start > millis(after)? {
            return Ok(start);
        }
        month += 1;
        if month > 12 {
            month = 1;
            year += 1;
        }
    }
    Err(RemindersError::Time(
        "no month could be found in the next year".into(),
    ))
}

/// The first `month`/`day` of a year at `time` after `after`, the month's
/// last day when it is shorter.
pub(super) fn yearly_at_or_after(
    date: Date,
    month: i8,
    day: i8,
    time: jiff::civil::Time,
    zone: &TimeZone,
    after: Timestamp,
) -> Result<u64, RemindersError> {
    for year in (date.year()..).take(3) {
        let candidate = clamped_date(year, month, day)?;
        let start = at(
            candidate.at(time.hour(), time.minute(), time.second(), 0),
            zone,
        )?;
        if start > millis(after)? {
            return Ok(start);
        }
    }
    Err(RemindersError::Time(
        "no year could be found in the next two".into(),
    ))
}

/// `day` of `month`, or its last day when the month is shorter.
fn clamped_date(year: i16, month: i8, day: i8) -> Result<Date, RemindersError> {
    let first = Date::new(year, month, 1).map_err(jiff_error)?;
    let day = day.min(first.days_in_month());
    Date::new(year, month, day).map_err(jiff_error)
}

/// A timestamp in milliseconds since the Unix epoch.
pub(crate) fn millis(timestamp: Timestamp) -> Result<u64, RemindersError> {
    u64::try_from(timestamp.as_millisecond())
        .map_err(|_out_of_range| RemindersError::Time("before the Unix epoch".into()))
}

/// The timestamp of milliseconds since the Unix epoch.
pub(super) fn timestamp(ms: u64) -> Result<Timestamp, RemindersError> {
    i64::try_from(ms)
        .map_err(|_out_of_range| RemindersError::Time("after the clock's range".into()))
        .and_then(|ms| Timestamp::from_millisecond(ms).map_err(jiff_error))
}

/// `jiff`'s reason, as a message for the model.
#[expect(
    clippy::needless_pass_by_value,
    reason = "passed as a `map_err` function"
)]
fn jiff_error(error: jiff::Error) -> RemindersError {
    RemindersError::Time(error.to_string())
}
