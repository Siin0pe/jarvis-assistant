//! The reminders file: what `reminders.json` holds, and every change made to
//! it. One task changes it at a time, so its order is kept.

use std::fmt::Write as _;

use jarvis_protocol::{Timestamp, UpcomingItem};
use jiff::civil::DateTime;

use crate::error::RemindersError;
use crate::model::{self, DayName, Reminder, Repeat};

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

/// What the model reads after a reminder that was there already.
const TWIN: &str =
    " Another reminder with the same text rings at the same time: tell the user there are two.";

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
        self.add(new, None, now_ms, id)
    }

    /// [`create`](Self::create), for a delay that ends at the instant `ends`,
    /// of which the date of `new` is the local time. When the clocks go back,
    /// that time comes twice: the reminder is then postponed to the right one.
    ///
    /// # Errors
    ///
    /// Those of [`create`](Self::create).
    pub(crate) fn create_at(
        &mut self,
        new: NewReminder,
        ends: jiff::Timestamp,
        now_ms: u64,
        id: String,
    ) -> Result<String, RemindersError> {
        self.add(new, Some(ends), now_ms, id)
    }

    /// Adds a reminder, at its date or at the instant `ends`.
    fn add(
        &mut self,
        new: NewReminder,
        ends: Option<jiff::Timestamp>,
        now_ms: u64,
        id: String,
    ) -> Result<String, RemindersError> {
        let mut reminder = Reminder {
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
        let ends = ends.map(model::millis).transpose()?;
        let first = reminder.first_ms()?;
        reminder.snoozed_until_ms = ends.filter(|ends| *ends != first);
        if reminder.snoozed_until_ms.is_none() {
            to_come(&reminder, now_ms)?;
        }
        let said = describe(&reminder, now_ms)?;
        let twin = if self.has_twin(&reminder)? { TWIN } else { "" };
        self.reminders.push(reminder);
        Ok(format!("Reminder created: {said}.{twin}"))
    }

    /// Whether a reminder with the text of `new` already rings within a minute
    /// of it: a timer asked for again, after a wrong answer, leaves two.
    fn has_twin(&self, new: &Reminder) -> Result<bool, RemindersError> {
        let Some(at) = next_ms(new)? else {
            return Ok(false);
        };
        let text = new.text.to_lowercase();
        for reminder in &self.reminders {
            if reminder.text.to_lowercase() == text
                && next_ms(reminder)?.is_some_and(|next| next.abs_diff(at) < MINUTE_MS)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// What the model reads after a new timer when others still run, so the
    /// user is told: « mets plutôt vingt minutes » may add one where they
    /// wanted another length (JAR-526). Empty when none runs.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn timers_running(&self, now_ms: u64) -> Result<String, RemindersError> {
        let mut count = 0_usize;
        let mut nearest = None;
        for reminder in &self.reminders {
            if !reminder.is_a_timer() {
                continue;
            }
            let Some(next) = next_ms(reminder)?.filter(|next| *next > now_ms) else {
                continue;
            };
            count += 1;
            if nearest.is_none_or(|(first, _)| next < first) {
                nearest = Some((next, reminder));
            }
        }
        let Some((_, first)) = nearest else {
            return Ok(String::new());
        };
        Ok(format!(
            " This is one more timer: {count} already running, the next one {}. Nothing replaced \
             it. Tell the user it still runs, and ask whether to cancel it.",
            describe(first, now_ms)?
        ))
    }

    /// Every reminder, the next to ring first, with its next occurrence as
    /// said at `now_ms`: the model reads the first line for the answer.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn list(&self, now_ms: u64) -> Result<String, RemindersError> {
        if self.reminders.is_empty() {
            return Ok("No reminder.".to_owned());
        }
        let mut nearest = Vec::with_capacity(self.reminders.len());
        for reminder in &self.reminders {
            nearest.push((next_ms(reminder)?.unwrap_or(u64::MAX), reminder));
        }
        nearest.sort_by_key(|(next, _)| *next);
        let mut text = String::new();
        for (_, reminder) in nearest {
            let line = describe(reminder, now_ms)?;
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
        self.change(id, change, None, now_ms)
    }

    /// [`update`](Self::update), for a delay that ends at the instant `ends`,
    /// of which the new date of `change` is the local time, as
    /// [`create_at`](Self::create_at).
    ///
    /// # Errors
    ///
    /// Those of [`update`](Self::update).
    pub(crate) fn update_at(
        &mut self,
        id: &str,
        change: Change,
        ends: jiff::Timestamp,
        now_ms: u64,
    ) -> Result<String, RemindersError> {
        self.change(id, change, Some(ends), now_ms)
    }

    /// Changes a reminder, to its new date or to the instant `ends`.
    fn change(
        &mut self,
        id: &str,
        change: Change,
        ends: Option<jiff::Timestamp>,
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
        let before = describe(&reminder, now_ms)
            .unwrap_or_else(|error| format!("« {} » ({error})", reminder.text));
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
            let ends = ends.map(model::millis).transpose()?;
            let first = reminder.first_ms()?;
            reminder.last_rung_ms = None;
            reminder.snoozed_until_ms = ends.filter(|ends| *ends != first);
            if reminder.snoozed_until_ms.is_none() {
                to_come(&reminder, now_ms)?;
            }
        }
        let after = describe(&reminder, now_ms)?;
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
        let due = next_ms(reminder)?;
        if let Some(due) = due.filter(|due| *due <= now_ms) {
            reminder.last_rung_ms = Some(reminder.last_rung_ms.unwrap_or(0).max(due));
        }
        reminder.snoozed_until_ms = None;
        let said = describe(reminder, now_ms)?;
        Ok(format!("« {} » is done; {said}.", reminder.text))
    }

    /// Postpones a reminder by `minutes`.
    ///
    /// # Errors
    ///
    /// [`RemindersError::Unknown`] when no reminder has the id,
    /// [`RemindersError::NotRung`] when it is a timer that still runs, and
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
        if reminder.is_a_timer() && next_ms(reminder)?.is_some_and(|next| next > now_ms) {
            return Err(RemindersError::NotRung);
        }
        let delay = u64::from(minutes)
            .checked_mul(MINUTE_MS)
            .ok_or_else(|| RemindersError::Time("the delay is too long".into()))?;
        let until = now_ms
            .checked_add(delay)
            .ok_or_else(|| RemindersError::Time("the delay is too long".into()))?;
        reminder.snoozed_until_ms = Some(until);
        let local = local_from(until, &reminder.time_zone, now_ms)?;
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
            let occurrence = next_ms(reminder)?;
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

    /// The reminder that rings first, with its time; `None` when none will
    /// ring again.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn next_up(&self) -> Result<Option<UpcomingItem>, RemindersError> {
        let mut first: Option<(u64, &Reminder)> = None;
        for reminder in &self.reminders {
            if let Some(occurrence) = next_ms(reminder)?
                && first.is_none_or(|(at, _)| occurrence < at)
            {
                first = Some((occurrence, reminder));
            }
        }
        Ok(first.map(|(at, reminder)| UpcomingItem {
            at_ms: Timestamp::new(at),
            title: reminder.text.clone(),
        }))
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
        let current = next_ms(reminder)?;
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

/// When a reminder next rings: the end of its postponement, or its next
/// occurrence; `None` once a one-time reminder has rung.
pub(crate) fn next_ms(reminder: &Reminder) -> Result<Option<u64>, RemindersError> {
    match reminder.snoozed_until_ms {
        Some(snoozed) => Ok(Some(snoozed)),
        None => reminder.next_after(reminder.last_rung_ms),
    }
}

/// What a reminder is and when it next rings, as said at `now_ms`, for the
/// model and the list. « rings today » has the day read right more often than
/// « next today » (JAR-649).
fn describe(reminder: &Reminder, now_ms: u64) -> Result<String, RemindersError> {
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
        Some(snoozed) => format!(
            "postponed to {}",
            local_from(snoozed, &reminder.time_zone, now_ms)?
        ),
        None => match reminder.next_after(reminder.last_rung_ms)? {
            Some(occurrence) => format!(
                "rings {}",
                local_from(occurrence, &reminder.time_zone, now_ms)?
            ),
            None => "already rung".to_owned(),
        },
    };
    Ok(format!("« {} » ({repeat}), {next}", reminder.text))
}

/// Refuses a one-time reminder whose moment has passed at `now_ms`. The date
/// the model writes has no seconds: the present minute is not past.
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
    Ok(written(&model::local(ms, zone)?))
}

/// [`local`], after « today » or « tomorrow » when `ms` is that day at
/// `now_ms`: the model said « demain » of a reminder postponed by ten
/// minutes (JAR-526). The day comes first: written after the date, it was
/// mixed up with the next reminder's (JAR-649).
fn local_from(ms: u64, zone: &str, now_ms: u64) -> Result<String, RemindersError> {
    let at = model::local(ms, zone)?;
    let today = model::local(now_ms, zone)?.date();
    let near = if at.date() == today {
        "today, "
    } else if today.tomorrow().is_ok_and(|tomorrow| at.date() == tomorrow) {
        "tomorrow, "
    } else {
        ""
    };
    Ok(format!("{near}{}", written(&at)))
}

/// A moment as the model reads it.
fn written(at: &jiff::ZonedDateTime) -> String {
    at.strftime("%Y-%m-%d %H:%M (UTC%:z), %A").to_string()
}

#[cfg(test)]
mod tests;
