//! The date a reminder was recorded at, as its receipt shows it in each of
//! Jarvis's languages (ADR-0230). The dates come from CLDR, through ICU.

use jarvis_protocol::{Lang, Localized};

use crate::model::{self, Reminder};
use crate::store::next_ms;
use crate::words::Words;

/// When `reminder` next rings, as written at `now_ms`. `None` once it has rung,
/// or when the date cannot be written: the receipt then shows none.
pub(crate) fn date(reminder: &Reminder, now_ms: u64) -> Option<Localized> {
    let zone = &reminder.time_zone;
    let at = model::local(next_ms(reminder).ok()??, zone).ok()?;
    let now = model::local(now_ms, zone).ok()?;
    let in_language = |lang| Some(Words::new(lang)?.dated(&at, &now));
    Lang::ALL
        .into_iter()
        .try_fold(Localized::new(in_language(Lang::En)?), |texts, lang| {
            Some(texts.with(lang, in_language(lang)?))
        })
}

#[cfg(test)]
mod tests;
