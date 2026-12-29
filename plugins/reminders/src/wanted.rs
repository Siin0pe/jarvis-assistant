//! The reminders a listing is about: those of a word, those of some days.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::error::RemindersError;
use crate::model::Reminder;
use crate::period::Bounds;
use crate::store::{Store, are_twins, describe, next_ms};

/// A reminder, and when it rings in the days asked about.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ring<'a> {
    pub(crate) reminder: &'a Reminder,
    /// `None` once a one-time reminder has rung.
    pub(crate) at_ms: Option<u64>,
}

impl Store {
    /// The reminders whose text holds `text`, that ring within `days`, the
    /// next to ring first. The model may give either wrong, and a reminder
    /// must not look gone: a word none holds is ignored, and so are the days
    /// when the reminder named rings on another.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn wanted(
        &self,
        text: Option<&str>,
        days: Option<Bounds>,
    ) -> Result<Vec<Ring<'_>>, RemindersError> {
        let word = text.map(|text| text.trim().to_lowercase());
        let mut named: Vec<&Reminder> = match word.filter(|word| !word.is_empty()) {
            Some(word) => {
                let holds = |one: &&Reminder| one.text.to_lowercase().contains(&word);
                self.reminders.iter().filter(holds).collect()
            }
            None => Vec::new(),
        };
        let is_named = !named.is_empty();
        if !is_named {
            named = self.reminders.iter().collect();
        }
        if let Some(days) = days {
            let within = rings(&named, |reminder| first_within(reminder, days))?;
            let within: Vec<Ring<'_>> = within
                .into_iter()
                .filter(|ring| ring.at_ms.is_some())
                .collect();
            if !(within.is_empty() && is_named) {
                return Ok(within);
            }
        }
        rings(&named, next_ms)
    }

    /// How many reminders still ring, but not within `days`: said with the
    /// list, so that days understood wrong never hide one.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn outside(&self, days: Bounds) -> Result<usize, RemindersError> {
        let mut outside = 0;
        for reminder in &self.reminders {
            let rings = next_ms(reminder)?.is_some();
            if rings && first_within(reminder, days)?.is_none() {
                outside += 1;
            }
        }
        Ok(outside)
    }

    /// The reminders to tell with the `new` one: its twin and, when it is a
    /// timer (`timer`), those that still run at `now_ms`.
    ///
    /// # Errors
    ///
    /// When a stored reminder's date or time zone cannot be used.
    pub(crate) fn beside(
        &self,
        new: &Reminder,
        timer: bool,
        now_ms: u64,
    ) -> Result<Vec<Ring<'_>>, RemindersError> {
        let mut beside = Vec::new();
        for reminder in self.reminders.iter().filter(|one| one.id != new.id) {
            let runs = timer
                && reminder.is_a_timer()
                && next_ms(reminder)?.is_some_and(|next| next > now_ms);
            if runs || are_twins(reminder, new)? {
                beside.push(reminder);
            }
        }
        rings(&beside, next_ms)
    }
}

/// Each of `reminders` with its moment, the first one first.
fn rings<'a>(
    reminders: &[&'a Reminder],
    at: impl Fn(&Reminder) -> Result<Option<u64>, RemindersError>,
) -> Result<Vec<Ring<'a>>, RemindersError> {
    let mut rings = Vec::with_capacity(reminders.len());
    for reminder in reminders {
        let at_ms = at(reminder)?;
        rings.push(Ring { reminder, at_ms });
    }
    rings.sort_by_key(|ring| ring.at_ms.unwrap_or(u64::MAX));
    Ok(rings)
}

/// When `reminder` first rings within `days`.
fn first_within(reminder: &Reminder, days: Bounds) -> Result<Option<u64>, RemindersError> {
    let next = match next_ms(reminder)? {
        Some(next) if next < days.start_ms => {
            reminder.next_after(Some(days.start_ms.saturating_sub(1)))?
        }
        next => next,
    };
    Ok(next.filter(|next| (days.start_ms..days.end_ms).contains(next)))
}

/// `rings` as the model reads them at `now_ms`: each reminder's id and next
/// occurrence.
///
/// # Errors
///
/// When a stored reminder's date or time zone cannot be used.
pub(crate) fn lines(rings: &[Ring<'_>], now_ms: u64) -> Result<String, RemindersError> {
    if rings.is_empty() {
        return Ok("No reminder.".to_owned());
    }
    let mut text = String::new();
    for Ring { reminder, .. } in rings {
        let line = describe(reminder, now_ms)?;
        // Writing to a `String` cannot fail.
        writeln!(text, "- {}: {line}", reminder.id).ok();
    }
    Ok(text)
}

/// The names of the reminders `rings` lists, by id, for the permission card
/// (ADR-0112).
pub(crate) fn names(rings: &[Ring<'_>]) -> BTreeMap<String, String> {
    rings
        .iter()
        .map(|Ring { reminder, .. }| (reminder.id.clone(), reminder.text.clone()))
        .collect()
}

#[cfg(test)]
impl Store {
    /// Every reminder, as the model reads them.
    pub(crate) fn list(&self, now_ms: u64) -> Result<String, RemindersError> {
        lines(&self.wanted(None, None)?, now_ms)
    }
}
