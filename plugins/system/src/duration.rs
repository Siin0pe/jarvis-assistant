//! The time between two times of a day, and the time a thing begins or ends,
//! told apart by the call's fields: in an expression, the model took 21:15 from
//! 6:00 and lost the night (JAR-567).

use jiff::civil::Time;
use serde::Deserialize;
use serde_json::Number;

use crate::calculate::calculate;
use crate::error::SystemError;

/// What a call asks: the other time is the one it gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Asked {
    /// When it begins, from when it ends.
    Start,
    /// When it ends, from when it begins.
    End,
}

/// When a thing that lasts `lasts`, `03:10`, begins or ends, from the other
/// `known` time, `16:45`.
///
/// # Errors
///
/// [`SystemError::NoLasts`] with no time it lasts, and [`SystemError::BadTime`]
/// for what is not written `HH:MM`.
pub fn when(asked: Asked, known: &str, lasts: &str) -> Result<String, SystemError> {
    if lasts.is_empty() {
        return Err(SystemError::NoLasts);
    }
    let sign = match asked {
        Asked::Start => '-',
        Asked::End => '+',
    };
    let lasts = parsed(lasts)?;
    calculate(&format!(
        "{} {sign} {} h {} min",
        time(known)?,
        lasts.hour(),
        lasts.minute()
    ))
}

/// The time from `start` to `end`, `21:15` and `06:00`, the next day when it
/// comes before; less `pause` minutes, then `times` over, then paid or used at
/// `per_hour`.
///
/// # Errors
///
/// [`SystemError::BadTime`] for what is no time of day, and
/// [`SystemError::Calculation`] for the same time twice.
pub fn duration(
    start: &str,
    end: &str,
    pause: u32,
    times: u32,
    per_hour: Option<&Number>,
) -> Result<String, SystemError> {
    let mut expression = format!("{}/{}", time(start)?, time(end)?);
    let mut told = vec![calculate(&expression)?];
    if pause > 0 {
        expression = format!("({expression} - {pause} min)");
        told.push(calculate(&expression)?);
    }
    if times > 1 {
        expression = format!("{expression} * {times}");
        told.push(calculate(&expression)?);
    }
    if let Some(rate) = per_hour {
        told.push(calculate(&format!("{expression} * {rate} / (1 h)"))?);
    }
    Ok(told.join("\n"))
}

/// `written` as ISO 8601 writes it, `06:00`.
fn time(written: &str) -> Result<String, SystemError> {
    parsed(written).map(|time| time.strftime("%H:%M").to_string())
}

fn parsed(written: &str) -> Result<Time, SystemError> {
    Time::strptime("%H:%M", written).map_err(|_not_a_time| SystemError::BadTime(written.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::{Asked, Number, SystemError, duration, when};

    #[test]
    fn a_night_ends_the_next_day() {
        for (start, end, pause, times, told) in [
            ("23:40", "7:15", 0, 1, "23:40/07:15 = 7 h 35 min"),
            ("8:30", "17:15", 0, 0, "08:30/17:15 = 8 h 45 min"),
            (
                "21:15",
                "06:00",
                0,
                3,
                "21:15/06:00 = 8 h 45 min\n21:15/06:00 * 3 = 26 h 15 min",
            ),
            (
                "07:00",
                "15:00",
                30,
                6,
                "07:00/15:00 = 8 h\n(07:00/15:00 - 30 min) = 7 h 30 min\n\
                 (07:00/15:00 - 30 min) * 6 = 45 h",
            ),
        ] {
            assert_eq!(
                duration(start, end, pause, times, None).ok().as_deref(),
                Some(told)
            );
        }
    }

    #[test]
    fn hours_are_paid_at_a_rate() {
        let paid = |rate: &str, pause| {
            let rate: Number = serde_json::from_str(rate).expect("a number");
            duration("22:00", "05:30", pause, 6, Some(&rate)).expect("a pay")
        };
        assert!(paid("12", 0).ends_with("\n22:00/05:30 * 6 * 12 / (1 h) = 540"));
        assert!(paid("13.5", 30).ends_with("\n(22:00/05:30 - 30 min) * 6 * 13.5 / (1 h) = 567"));
    }

    #[test]
    fn a_start_or_an_end_is_worked_out_from_the_other() {
        for (asked, known, lasts, told) in [
            (
                Asked::End,
                "23:55",
                "11:40",
                "23:55 + 11 h 40 min = 11:35 the next day",
            ),
            (Asked::Start, "20:00", "01:45", "20:00 - 1 h 45 min = 18:15"),
            (
                Asked::Start,
                "6:15",
                "07:30",
                "06:15 - 7 h 30 min = 22:45 the day before",
            ),
        ] {
            assert_eq!(when(asked, known, lasts).ok().as_deref(), Some(told));
        }
        for (known, lasts) in [("6h15", "07:30"), ("06:15", "7h30")] {
            let refused = when(Asked::Start, known, lasts);
            assert!(
                matches!(refused, Err(SystemError::BadTime(_))),
                "{known} {lasts}"
            );
        }
    }

    #[test]
    fn both_times_given_are_sent_to_the_other_tool() {
        let refused = when(Asked::End, "22:10", "");
        assert!(matches!(refused, Err(SystemError::NoLasts)));
    }

    #[test]
    fn what_is_no_time_of_day_is_refused() {
        for (start, end) in [
            ("21h15", "06:00"),
            ("25:00", "06:00"),
            ("21:75", "06:00"),
            ("", "06:00"),
            ("21:15", "6:00 * 2"),
        ] {
            let refused = duration(start, end, 0, 1, None);
            assert!(
                matches!(refused, Err(SystemError::BadTime(_))),
                "{start} {end}"
            );
        }
        // Nothing, or a whole day.
        assert!(matches!(
            duration("08:00", "08:00", 0, 1, None),
            Err(SystemError::Calculation(_))
        ));
    }
}
