//! The date and time, here or in another time zone, by the time zone
//! database of `jiff`: the model never works out an offset itself.

use jiff::ZonedDateTime;
use jiff::tz::TimeZone;

use crate::error::SystemError;

/// The user's own date and time.
const HERE: &str = "%A %-d %B %Y, %H:%M (%Q)";

/// The date and time of another place, alone: with the user's time or the
/// gap beside it, the model mixed the two up (82 and 86 right answers of 96
/// in a follow-up, against 96 of 96).
const THERE: &str = "It is %H:%M in %Q, on %A %-d %B %Y.";

/// The date, time, weekday and time zone: the user's, or those of `zone`,
/// an IANA name (« Asia/Tokyo »).
///
/// # Errors
///
/// [`SystemError::UnknownZone`] when no time zone has this name.
pub fn time(zone: Option<&str>) -> Result<String, SystemError> {
    let here = ZonedDateTime::now();
    zone.map_or_else(
        || Ok(here.strftime(HERE).to_string()),
        |zone| elsewhere(&here, zone),
    )
}

/// The time in `zone` when it is `here` for the user.
fn elsewhere(here: &ZonedDateTime, zone: &str) -> Result<String, SystemError> {
    let zone = TimeZone::get(zone).map_err(|_unknown| SystemError::UnknownZone(zone.to_owned()))?;
    Ok(here.with_time_zone(zone).strftime(THERE).to_string())
}

#[cfg(test)]
mod tests {
    use super::{elsewhere, time};

    fn told(here: &str, zone: &str) -> String {
        elsewhere(&here.parse().expect("a time"), zone).expect("a zone")
    }

    #[test]
    fn another_zone_is_given_with_its_own_day_in_winter_and_in_summer() {
        for (here, zone, there) in [
            (
                "2026-12-22T17:10",
                "Asia/Tokyo",
                "01:10 in Asia/Tokyo, on Wednesday 23 December",
            ),
            // Summer time in Paris, none in Tokyo.
            (
                "2026-07-14T17:10",
                "Asia/Tokyo",
                "00:10 in Asia/Tokyo, on Wednesday 15 July",
            ),
            (
                "2026-12-22T03:00",
                "America/New_York",
                "21:00 in America/New_York, on Monday 21 December",
            ),
            (
                "2026-12-22T17:10",
                "Asia/Kolkata",
                "21:40 in Asia/Kolkata, on Tuesday 22 December",
            ),
        ] {
            let told = told(&format!("{here}[Europe/Paris]"), zone);
            assert_eq!(told, format!("It is {there} 2026."));
        }
    }

    #[test]
    fn an_unknown_zone_is_an_error_that_says_what_to_give() {
        for zone in ["Tokyo", "", "Asia/Nowhere", "../zone"] {
            let error = time(Some(zone)).expect_err(zone).to_string();
            assert!(error.contains("unknown_time_zone"), "{error}");
            assert!(error.contains("IANA name"), "{error}");
        }
    }

    #[test]
    fn with_no_zone_only_the_users_time_is_given() {
        let here = time(None).expect("the time");
        assert!(!here.starts_with("It is"), "{here}");
    }

    #[test]
    fn the_time_names_the_weekday_and_the_time_zone() {
        let now = time(None).expect("the time");
        let weekdays = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ];
        assert!(weekdays.iter().any(|day| now.starts_with(day)), "{now}");
        assert!(now.ends_with(')'), "{now}");
    }
}
