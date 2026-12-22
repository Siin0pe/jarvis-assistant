//! The reminders file: what `reminders.json` holds, and every change made to
//! it. One task changes it at a time, so its order is kept.

use std::fmt::Write as _;

use jiff::civil::DateTime;

use crate::error::RemindersError;
use crate::model::{DayName, Reminder, Repeat};

pub(crate) mod file;

/// A reminder to create, from the model's arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NewReminder {
    /// What to be reminded of.
    pub(crate) text: String,
    /// The first occurrence, as local date and time.
    pub(crate) at: DateTime,
    /// The IANA time zone of the local time.
    pub(crate) time_zone: String,
    /// How it comes back.
    pub(crate) repeat: Repeat,
    /// The chosen weekdays of a weekly repeat.
    pub(crate) days: Vec<DayName>,
}

/// A change to a reminder; a field left out keeps its value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Change {
    /// A new text.
    pub(crate) text: Option<String>,
    /// A new first occurrence.
    pub(crate) at: Option<DateTime>,
    /// A new time zone.
    pub(crate) time_zone: Option<String>,
    /// A new repeat.
    pub(crate) repeat: Option<Repeat>,
    /// New weekdays.
    pub(crate) days: Option<Vec<DayName>>,
}

impl Change {
    /// Whether it changes when the reminder rings.
    fn reschedules(&self) -> bool {
        self.at.is_some()
            || self.time_zone.is_some()
            || self.repeat.is_some()
            || self.days.is_some()
    }
}

/// One reminder that has come due, as the scheduler reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Due {
    /// The reminder.
    pub(crate) id: String,
    /// What to say.
    pub(crate) text: String,
    /// The occurrence that came due, in milliseconds since the Unix epoch.
    pub(crate) occurrence_ms: u64,
}

/// A minute, in milliseconds.
const MINUTE_MS: u64 = 60_000;

/// Every reminder of the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Store {
    /// The reminders, in the order they were created.
    pub(crate) reminders: Vec<Reminder>,
}

impl Store {
    /// Adds a reminder and says when it will ring.
    ///
    /// # Errors
    ///
    /// [`RemindersError::BadText`] or [`RemindersError::Invalid`] when the
    /// reminder cannot be used, [`RemindersError::Past`] when its only
    /// occurrence has passed.
    pub(crate) fn create(
        &mut self,
        new: NewReminder,
        now_ms: u64,
        id: String,
    ) -> Result<String, RemindersError> {
        let reminder = Reminder {
            id,
            text: new.text.trim().to_owned(),
            at: new.at.to_string(),
            time_zone: new.time_zone,
            repeat: new.repeat,
            days: new.days,
            created_at_ms: now_ms,
            last_rung_ms: None,
            snoozed_until_ms: None,
        };
        reminder.check()?;
        to_come(&reminder, now_ms)?;
        let said = describe(&reminder)?;
        self.reminders.push(reminder);
        Ok(format!("Reminder created: {said}."))
    }

    /// Every reminder, with its next occurrence.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn list(&self) -> Result<String, RemindersError> {
        if self.reminders.is_empty() {
            return Ok("No reminder.".to_owned());
        }
        let mut text = String::new();
        for reminder in &self.reminders {
            let line = describe(reminder)?;
            // Writing to a `String` cannot fail.
            // The card of a step on this reminder reads its name from this
            // line (ADR-0112).
            writeln!(text, "- {}: {line}", reminder.id).ok();
        }
        Ok(text)
    }

    /// Changes a reminder; a changed schedule starts it anew, and the result
    /// gives the reminder before and after the change.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Unknown`] when no reminder has the id, and the
    /// errors of [`create`](Self::create), leaving the reminder as it was.
    pub(crate) fn update(
        &mut self,
        id: &str,
        change: Change,
        now_ms: u64,
    ) -> Result<String, RemindersError> {
        let reschedules = change.reschedules();
        let index = self
            .reminders
            .iter()
            .position(|reminder| reminder.id == id)
            .ok_or_else(|| RemindersError::Unknown(id.to_owned()))?;
        let mut reminder = self.reminders[index].clone();
        // A reminder whose occurrence cannot be told (a snooze past the
        // clock's range) is still changed: a new date is what repairs it.
        let before =
            describe(&reminder).unwrap_or_else(|error| format!("« {} » ({error})", reminder.text));
        if let Some(text) = change.text {
            text.trim().clone_into(&mut reminder.text);
        }
        if let Some(at) = change.at {
            reminder.at = at.to_string();
        }
        if let Some(time_zone) = change.time_zone {
            reminder.time_zone = time_zone;
        }
        if let Some(repeat) = change.repeat {
            reminder.repeat = repeat;
            if repeat != Repeat::Weekly {
                reminder.days.clear();
            }
        }
        if let Some(days) = change.days {
            reminder.days = days;
        }
        reminder.check()?;
        if reschedules {
            to_come(&reminder, now_ms)?;
            reminder.last_rung_ms = None;
            reminder.snoozed_until_ms = None;
        }
        let after = describe(&reminder)?;
        self.reminders[index] = reminder;
        Ok(format!("Reminder updated: was {before}; now {after}."))
    }

    /// Marks a reminder as done: a one-time one goes, a repeating one keeps
    /// its next occurrence.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Unknown`] when no reminder has the id.
    pub(crate) fn done(&mut self, id: &str, now_ms: u64) -> Result<String, RemindersError> {
        let index = self
            .reminders
            .iter()
            .position(|reminder| reminder.id == id)
            .ok_or_else(|| RemindersError::Unknown(id.to_owned()))?;
        if self.reminders[index].repeat == Repeat::Once {
            let reminder = self.reminders.remove(index);
            return Ok(format!("« {} » is done and gone.", reminder.text));
        }
        let reminder = &mut self.reminders[index];
        let due = match reminder.snoozed_until_ms {
            Some(snoozed) => Some(snoozed),
            None => reminder.next_after(reminder.last_rung_ms)?,
        };
        if let Some(due) = due.filter(|due| *due <= now_ms) {
            reminder.last_rung_ms = Some(reminder.last_rung_ms.unwrap_or(0).max(due));
        }
        reminder.snoozed_until_ms = None;
        let said = describe(reminder)?;
        Ok(format!("« {} » is done; {said}.", reminder.text))
    }

    /// Postpones a reminder by `minutes`.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Unknown`] when no reminder has the id, and
    /// [`RemindersError::Time`] when the delay is out of the clock's range.
    pub(crate) fn snooze(
        &mut self,
        id: &str,
        minutes: u32,
        now_ms: u64,
    ) -> Result<String, RemindersError> {
        if minutes == 0 {
            return Err(RemindersError::Invalid(
                "the delay must be at least one minute".into(),
            ));
        }
        let reminder = self
            .reminders
            .iter_mut()
            .find(|reminder| reminder.id == id)
            .ok_or_else(|| RemindersError::Unknown(id.to_owned()))?;
        let delay = u64::from(minutes)
            .checked_mul(MINUTE_MS)
            .ok_or_else(|| RemindersError::Time("the delay is too long".into()))?;
        let until = now_ms
            .checked_add(delay)
            .ok_or_else(|| RemindersError::Time("the delay is too long".into()))?;
        reminder.snoozed_until_ms = Some(until);
        let local = local(until, &reminder.time_zone)?;
        Ok(format!("« {} » will ring again at {local}.", reminder.text))
    }

    /// Deletes a reminder and its series.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Unknown`] when no reminder has the id.
    pub(crate) fn cancel(&mut self, id: &str) -> Result<String, RemindersError> {
        let index = self
            .reminders
            .iter()
            .position(|reminder| reminder.id == id)
            .ok_or_else(|| RemindersError::Unknown(id.to_owned()))?;
        let reminder = self.reminders.remove(index);
        Ok(format!("« {} » is cancelled.", reminder.text))
    }

    /// The reminders that have come due, in the order they were created.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn due(&self, now_ms: u64) -> Result<Vec<Due>, RemindersError> {
        let mut due = Vec::new();
        for reminder in &self.reminders {
            let occurrence = match reminder.snoozed_until_ms {
                Some(snoozed) => Some(snoozed),
                None => reminder.next_after(reminder.last_rung_ms)?,
            };
            if let Some(occurrence_ms) = occurrence.filter(|due| *due <= now_ms) {
                due.push(Due {
                    id: reminder.id.clone(),
                    text: reminder.text.clone(),
                    occurrence_ms,
                });
            }
        }
        Ok(due)
    }

    /// The earliest occurrence among the reminders, in milliseconds since
    /// the Unix epoch; `None` when none will ring again.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn next_due(&self) -> Result<Option<u64>, RemindersError> {
        let mut next = None;
        for reminder in &self.reminders {
            let occurrence = match reminder.snoozed_until_ms {
                Some(snoozed) => Some(snoozed),
                None => reminder.next_after(reminder.last_rung_ms)?,
            };
            if let Some(occurrence) = occurrence {
                next = Some(next.map_or(occurrence, |next: u64| next.min(occurrence)));
            }
        }
        Ok(next)
    }

    /// Records that `due` rang, unless it changed meanwhile (a snooze, a
    /// new schedule, « c'est fait »): then the reminder is left as the user
    /// made it.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn mark_rung(&mut self, due: &Due, now_ms: u64) -> Result<(), RemindersError> {
        let Some(reminder) = self
            .reminders
            .iter_mut()
            .find(|reminder| reminder.id == due.id)
        else {
            return Ok(());
        };
        let current = match reminder.snoozed_until_ms {
            Some(snoozed) => Some(snoozed),
            None => reminder.next_after(reminder.last_rung_ms)?,
        };
        if current == Some(due.occurrence_ms) {
            // A repeating reminder that was missed for several days rings
            // once: the next occurrence is the first one after now, not
            // every one that was missed.
            reminder.last_rung_ms = Some(match reminder.repeat {
                Repeat::Once => due.occurrence_ms,
                _ => now_ms,
            });
            reminder.snoozed_until_ms = None;
        }
        Ok(())
    }
}

/// What a reminder is and when it next rings, for the model and the list.
fn describe(reminder: &Reminder) -> Result<String, RemindersError> {
    let repeat = match reminder.repeat {
        Repeat::Once => "once".to_owned(),
        Repeat::Daily => "every day".to_owned(),
        Repeat::Weekdays => "every weekday".to_owned(),
        Repeat::Weekly => {
            let days: Vec<String> = if reminder.days.is_empty() {
                vec![format!("{:?}", reminder.start()?.weekday())]
            } else {
                reminder.days.iter().map(|day| format!("{day:?}")).collect()
            };
            format!("every {}", days.join(", "))
        }
        Repeat::Monthly => "every month".to_owned(),
        Repeat::Yearly => "every year".to_owned(),
    };
    let next = match reminder.snoozed_until_ms {
        Some(snoozed) => format!("postponed to {}", local(snoozed, &reminder.time_zone)?),
        None => match reminder.next_after(reminder.last_rung_ms)? {
            Some(occurrence) => local(occurrence, &reminder.time_zone)?,
            None => "already rung".to_owned(),
        },
    };
    Ok(format!("« {} » ({repeat}), next {next}", reminder.text))
}

/// Refuses a one-time reminder whose moment has passed at `now_ms`. Its
/// date has no seconds: the present minute is not past.
fn to_come(reminder: &Reminder, now_ms: u64) -> Result<(), RemindersError> {
    let first = reminder.first_ms()?;
    if reminder.repeat != Repeat::Once || first.saturating_add(MINUTE_MS) > now_ms {
        return Ok(());
    }
    Err(RemindersError::Past {
        at: local(first, &reminder.time_zone)?,
        now: local(now_ms, &reminder.time_zone)?,
    })
}

/// `ms` in `zone`, for example `2026-12-10 09:00 (UTC+01:00), Thursday`: the
/// weekday is written, as the model works it out wrong, and the date comes
/// first, as the plugin's window reads it.
fn local(ms: u64, zone: &str) -> Result<String, RemindersError> {
    let stamp = i64::try_from(ms)
        .map_err(|_out_of_range| RemindersError::Time("after the clock's range".into()))
        .and_then(|ms| {
            jiff::Timestamp::from_millisecond(ms)
                .map_err(|error| RemindersError::Time(error.to_string()))
        })?;
    let zone = jiff::tz::TimeZone::get(zone)
        .map_err(|error| RemindersError::Invalid(error.to_string()))?;
    Ok(stamp
        .to_zoned_datetime(zone)
        .strftime("%Y-%m-%d %H:%M (UTC%:z), %A")
        .to_string())
}

#[cfg(test)]
mod tests;
