//! The reminders as Jarvis tells them to the user, in each of its languages.
//!
//! The model wrote « demain » of a reminder of today (JAR-649): this text is
//! said as it is (ADR-0166). The dates come from CLDR, through ICU.

use std::fmt::Write as _;

use jarvis_protocol::{Lang, Localized};

use crate::model::Reminder;
use crate::period::Period;
use crate::store::next_ms;
use crate::wanted::Ring;
use crate::words::Words;

/// `rings`, in the order given, as said at `now_ms`, or that nothing rings in
/// the `days` asked about, which are said: the model may have given the wrong
/// ones. The `outside` that ring on other days are counted, so that none is
/// hidden. `None` when a date cannot be written: the model then answers.
pub(crate) fn list(
    rings: &[Ring<'_>],
    days: Option<Period>,
    outside: usize,
    now_ms: u64,
) -> Option<Localized> {
    in_each(|words| {
        let mut said = words.list(rings, days, now_ms)?;
        if outside > 0 {
            let other = words.other_days();
            write!(said, "\n{other}{outside}.").ok()?;
        }
        Some(said)
    })
}

/// `reminder`, just created or changed, and those `beside` it, as said at
/// `now_ms`.
pub(crate) fn noted(reminder: &Reminder, beside: &[Ring<'_>], now_ms: u64) -> Option<Localized> {
    let at_ms = next_ms(reminder).ok()?;
    let ring = Ring { reminder, at_ms };
    in_each(|words| {
        let noted = words.noted();
        let mut said = format!("{noted}{}", words.ring(ring, now_ms)?);
        let also = words.also();
        for other in beside {
            write!(said, "\n{also}{}", words.ring(*other, now_ms)?).ok()?;
        }
        Some(said)
    })
}

fn in_each(say: impl Fn(&Words) -> Option<String>) -> Option<Localized> {
    let in_language = |lang| -> Option<String> { say(&Words::new(lang)?) };
    Lang::ALL
        .into_iter()
        .try_fold(Localized::new(in_language(Lang::En)?), |texts, lang| {
            Some(texts.with(lang, in_language(lang)?))
        })
}

#[cfg(test)]
mod tests;
