//! Dates and times from the model, read in the user's time zone.

use jiff::civil::{Date, DateTime, Time};
use jiff::tz::TimeZone;
use jiff::{Timestamp, ZonedDateTime};

use crate::error::AgendaError;

/// A local date and time from the model: `2026-12-10T09:00`, with or
/// without seconds, or a date alone, read as its midnight.
///
/// # Errors
///
/// [`AgendaError::Invalid`] when the text is neither.
pub(crate) fn parse_local(text: &str) -> Result<DateTime, AgendaError> {
    let text = text.trim();
    if let Ok(datetime) = text.parse::<DateTime>() {
        return Ok(datetime);
    }
    if let Ok(date) = text.parse::<Date>() {
        return Ok(date.at(0, 0, 0, 0));
    }
    if let Ok(zoned) = text.parse::<ZonedDateTime>() {
        return Ok(zoned.datetime());
    }
    for format in ["%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"] {
        if let Ok(datetime) = DateTime::strptime(format, text) {
            return Ok(datetime);
        }
    }
    Err(AgendaError::Invalid(format!(
        "{text:?} is not a local date and time like 2026-12-10T09:00"
    )))
}

/// A time of day from the model, `09:00` or `09:00:00`.
///
/// # Errors
///
/// [`AgendaError::Invalid`] when the text is not one.
pub(crate) fn parse_time(text: &str) -> Result<Time, AgendaError> {
    text.trim()
        .parse::<Time>()
        .map_err(|_unparsed| AgendaError::Invalid(format!("{text:?} is not a time like 09:00")))
}

/// The time zone a call names, the system's when it names none.
///
/// # Errors
///
/// [`AgendaError::Invalid`] for a name the IANA database does not hold,
/// and [`AgendaError::NoTimeZone`] when the system's cannot be read.
pub(crate) fn zone(name: Option<&str>) -> Result<TimeZone, AgendaError> {
    match name {
        Some(name) => TimeZone::get(name)
            .map_err(|_unknown| AgendaError::Invalid(format!("{name:?} is not an IANA time zone"))),
        None => TimeZone::try_system().map_err(|error| AgendaError::NoTimeZone(error.to_string())),
    }
}

/// The instant of `datetime` in `zone`. A local time the zone skips moves
/// forward, as `jiff` resolves a gap.
///
/// # Errors
///
/// [`AgendaError::Invalid`] for a date out of `jiff`'s range.
pub(crate) fn instant(datetime: DateTime, zone: &TimeZone) -> Result<Timestamp, AgendaError> {
    datetime
        .to_zoned_datetime(zone.clone())
        .map(|zoned| zoned.timestamp())
        .map_err(|error| AgendaError::Invalid(format!("the date cannot be used: {error}")))
}

/// `at` as the model reads it, in `zone`: `2026-12-10 09:00`.
pub(crate) fn shown(at: Timestamp, zone: &TimeZone) -> String {
    at.to_zoned_datetime(zone.clone())
        .strftime("%Y-%m-%d %H:%M")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_date_alone_is_its_midnight_and_a_space_is_read_like_a_t() {
        assert_eq!(
            parse_local("2026-12-10").unwrap(),
            parse_local("2026-12-10T00:00").unwrap()
        );
        assert_eq!(
            parse_local("2026-12-10 09:30").unwrap(),
            parse_local("2026-12-10T09:30:00").unwrap()
        );
        assert!(parse_local("tomorrow").is_err());
    }

    #[test]
    fn an_unknown_zone_is_refused() {
        assert!(zone(Some("Europe/Paris")).is_ok());
        assert!(zone(Some("Mars/Olympus")).is_err());
    }
}
