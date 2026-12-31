//! A reminder, how often it comes back, and when it next falls due, in the
//! user's local time zone (`jiff`).

use jiff::civil::{DateTime, Weekday};
use jiff::tz::TimeZone;
use serde::de::value::{Error, StrDeserializer};
use serde::{Deserialize, Serialize};

use crate::error::RemindersError;

mod when;

use when::{
    at, at_or_after, monthly_at_or_after, timestamp, weekday_at_or_after, yearly_at_or_after,
};

pub(crate) use when::{local, millis, parse_at, system_zone};

/// The longest text a reminder may hold, proposed: the notice carries it
/// after « Rappel : » and before the final period, within the protocol's 300
/// characters (`PluginNotice::text`).
pub const MAX_TEXT_CHARS: usize = 250;

/// How a reminder comes back. `Once` is a reminder that rings one time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Repeat {
    /// One time only.
    #[default]
    Once,
    /// Every day.
    Daily,
    /// From Monday to Friday.
    Weekdays,
    /// The weekdays `days` names, else the start's own.
    Weekly,
    /// The start's day of the month, or the month's last day when shorter.
    Monthly,
    /// The start's month and day, or the month's last day when shorter.
    Yearly,
}

impl Repeat {
    /// Whether a reminder with this repeat needs the user to name a day
    /// (a day of the month or a date of the year).
    pub(crate) const fn needs_day(self) -> bool {
        matches!(self, Self::Monthly | Self::Yearly)
    }
}

/// A weekday, as the model and the file write it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DayName {
    /// Monday.
    Monday,
    /// Tuesday.
    Tuesday,
    /// Wednesday.
    Wednesday,
    /// Thursday.
    Thursday,
    /// Friday.
    Friday,
    /// Saturday.
    Saturday,
    /// Sunday.
    Sunday,
}

impl DayName {
    /// The weekday a code names: `thursday`.
    pub(crate) fn from_code(code: &str) -> Option<Self> {
        Self::deserialize(StrDeserializer::<Error>::new(code)).ok()
    }
}

impl From<DayName> for Weekday {
    fn from(day: DayName) -> Self {
        match day {
            DayName::Monday => Self::Monday,
            DayName::Tuesday => Self::Tuesday,
            DayName::Wednesday => Self::Wednesday,
            DayName::Thursday => Self::Thursday,
            DayName::Friday => Self::Friday,
            DayName::Saturday => Self::Saturday,
            DayName::Sunday => Self::Sunday,
        }
    }
}

impl From<Weekday> for DayName {
    fn from(day: Weekday) -> Self {
        match day {
            Weekday::Monday => Self::Monday,
            Weekday::Tuesday => Self::Tuesday,
            Weekday::Wednesday => Self::Wednesday,
            Weekday::Thursday => Self::Thursday,
            Weekday::Friday => Self::Friday,
            Weekday::Saturday => Self::Saturday,
            Weekday::Sunday => Self::Sunday,
        }
    }
}

/// One reminder, as `reminders.json` holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Reminder {
    /// Its id, a UUID v7.
    pub(crate) id: String,
    /// What the user asked to be reminded of.
    pub(crate) text: String,
    /// The first occurrence, as local date and time
    /// (`YYYY-MM-DDTHH:MM:SS`).
    pub(crate) at: String,
    /// The IANA time zone the local time is in, for example `Europe/Paris`.
    pub(crate) time_zone: String,
    /// How it comes back.
    #[serde(default)]
    pub(crate) repeat: Repeat,
    /// The weekdays of a `Weekly` repeat; empty means the start's own.
    #[serde(default)]
    pub(crate) days: Vec<DayName>,
    /// When it was created, in milliseconds since the Unix epoch.
    pub(crate) created_at_ms: u64,
    /// The last occurrence that rang, so a restart never rings it twice.
    #[serde(default)]
    pub(crate) last_rung_ms: Option<u64>,
    /// « Plus tard »: this instant replaces the schedule until it rings.
    #[serde(default)]
    pub(crate) snoozed_until_ms: Option<u64>,
}

impl Reminder {
    /// Checks what the types cannot express.
    ///
    /// # Errors
    ///
    /// [`RemindersError::BadText`] for an empty or too long text,
    /// [`RemindersError::Invalid`] for a date, a time zone or a set of
    /// weekdays a repeat cannot use.
    pub(crate) fn check(&self) -> Result<(), RemindersError> {
        if self.id.trim().is_empty() {
            return Err(RemindersError::Invalid("the reminder's id is empty".into()));
        }
        let text = self.text.trim();
        if text.is_empty() || text.chars().count() > MAX_TEXT_CHARS {
            return Err(RemindersError::BadText {
                max: MAX_TEXT_CHARS,
            });
        }
        self.start()?;
        self.zone()?;
        if !self.days.is_empty() && self.repeat != Repeat::Weekly {
            return Err(RemindersError::Invalid(
                "only a weekly repeat takes days".into(),
            ));
        }
        Ok(())
    }

    /// The first occurrence as local date and time.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Invalid`] when `at` is not a local date and time.
    pub(crate) fn start(&self) -> Result<DateTime, RemindersError> {
        parse_at(&self.at)
    }

    /// The reminder's time zone.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Invalid`] when the name is not an IANA time zone.
    pub(crate) fn zone(&self) -> Result<TimeZone, RemindersError> {
        TimeZone::get(&self.time_zone).map_err(|error| {
            RemindersError::Invalid(format!("{:?} is not a time zone: {error}", self.time_zone))
        })
    }

    /// The instant of the first occurrence, in milliseconds since the Unix
    /// epoch.
    ///
    /// # Errors
    ///
    /// As [`start`](Self::start) and [`zone`](Self::zone), or when the date
    /// is out of the clock's range.
    pub(crate) fn first_ms(&self) -> Result<u64, RemindersError> {
        at(self.start()?, &self.zone()?)
    }

    /// The occurrence that comes after `after_ms`, or the first occurrence
    /// when `after_ms` is `None`; `None` when a one-time reminder has no
    /// later one.
    ///
    /// # Errors
    ///
    /// As [`first_ms`](Self::first_ms).
    pub(crate) fn next_after(&self, after_ms: Option<u64>) -> Result<Option<u64>, RemindersError> {
        let first = self.first_ms()?;
        let Some(after) = after_ms else {
            return Ok(Some(first));
        };
        if after < first {
            return Ok(Some(first));
        }
        if self.repeat == Repeat::Once {
            return Ok(None);
        }
        let zone = self.zone()?;
        let after = timestamp(after)?;
        let local = after.to_zoned_datetime(zone.clone());
        let start = self.start()?;
        let time = start.time();
        let from = local.date();
        let date = match self.repeat {
            Repeat::Once => return Ok(None),
            Repeat::Daily => at_or_after(from, time, &zone, after)?,
            Repeat::Weekdays => weekday_at_or_after(from, None, time, &zone, after)?,
            Repeat::Weekly => {
                let days: Vec<Weekday> = if self.days.is_empty() {
                    vec![start.weekday()]
                } else {
                    self.days.iter().copied().map(Weekday::from).collect()
                };
                weekday_at_or_after(from, Some(&days), time, &zone, after)?
            }
            Repeat::Monthly => monthly_at_or_after(from, start.day(), time, &zone, after)?,
            Repeat::Yearly => {
                yearly_at_or_after(from, start.month(), start.day(), time, &zone, after)?
            }
        };
        Ok(Some(date))
    }
}

#[cfg(test)]
mod tests;
