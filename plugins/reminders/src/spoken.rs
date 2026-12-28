//! The reminders as Jarvis tells them to the user, in each of its languages.
//!
//! The model wrote « demain » of a reminder of today (JAR-649): this text is
//! said as it is (ADR-0166). The dates come from CLDR, through ICU.

use std::fmt::Write as _;

use icu_calendar::types::Weekday;
use icu_calendar::{Gregorian, Iso};
use icu_datetime::fieldsets::{self, enums::CompositeDateTimeFieldSet};
use icu_datetime::input::DateTime;
use icu_datetime::{FixedCalendarDateTimeFormatter, NoCalendarFormatter};
use icu_list::ListFormatter;
use icu_list::options::ListFormatterOptions;
use icu_locale_core::{Locale, locale};
use jarvis_protocol::{Lang, Localized};
use jiff::ZonedDateTime;
use jiff_icu::ConvertFrom as _;

use crate::model::{self, Reminder, Repeat};
use crate::period::Period;
use crate::store::next_ms;
use crate::wanted::Ring;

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
            let other = words.pick("Other days: ", "Autres jours : ");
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
        let noted = words.pick("Noted: ", "C'est noté : ");
        let mut said = format!("{noted}{}", words.ring(ring, now_ms)?);
        let also = words.pick("There is also: ", "Il y a aussi : ");
        for other in beside {
            write!(said, "\n{also}{}", words.ring(*other, now_ms)?).ok()?;
        }
        Some(said)
    })
}

fn in_each(say: impl Fn(&Words) -> Option<String>) -> Option<Localized> {
    Some(Localized {
        en: say(&Words::new(Lang::En)?)?,
        fr: say(&Words::new(Lang::Fr)?)?,
    })
}

type Dates<F> = FixedCalendarDateTimeFormatter<Gregorian, F>;

/// What writes a reminder in one language.
struct Words {
    lang: Lang,
    /// « 14:05 », « 2:05 PM ».
    time: NoCalendarFormatter<fieldsets::T>,
    /// « lundi ».
    weekday: Dates<fieldsets::E>,
    /// « lundi et jeudi ».
    and: ListFormatter,
    /// « mardi 29 décembre à 14:05 ».
    day: Dates<CompositeDateTimeFieldSet>,
    /// The same, with its year.
    day_and_year: Dates<CompositeDateTimeFieldSet>,
    /// « mardi 29 décembre 2026 ».
    date: Dates<fieldsets::YMDE>,
}

impl Words {
    fn new(lang: Lang) -> Option<Self> {
        let locale: Locale = match lang {
            Lang::En => locale!("en"),
            Lang::Fr => locale!("fr"),
        };
        let day = fieldsets::MDE::long().with_time_hm();
        let day_and_year = fieldsets::YMDE::long().with_time_hm();
        Some(Self {
            lang,
            time: NoCalendarFormatter::try_new((&locale).into(), fieldsets::T::hm()).ok()?,
            weekday: Dates::try_new((&locale).into(), fieldsets::E::long()).ok()?,
            and: ListFormatter::try_new_and((&locale).into(), ListFormatterOptions::default())
                .ok()?,
            day: Dates::try_new((&locale).into(), day).ok()?.cast_into_fset(),
            day_and_year: Dates::try_new((&locale).into(), day_and_year)
                .ok()?
                .cast_into_fset(),
            date: Dates::try_new((&locale).into(), fieldsets::YMDE::long()).ok()?,
        })
    }

    /// The words no standard gives.
    fn pick<'a>(&self, en: &'a str, fr: &'a str) -> &'a str {
        match self.lang {
            Lang::En => en,
            Lang::Fr => fr,
        }
    }

    fn list(&self, rings: &[Ring<'_>], days: Option<Period>, now_ms: u64) -> Option<String> {
        if rings.is_empty() {
            let none = self.pick("No reminder", "Aucun rappel");
            return Some(match days {
                None => format!("{none}."),
                Some(Period { first, last }) if first == last => {
                    format!("{none}, {}.", self.date(first))
                }
                Some(Period { first, last }) => {
                    format!("{none}, {} – {}.", self.date(first), self.date(last))
                }
            });
        }
        let lines: Option<Vec<String>> =
            rings.iter().map(|ring| self.ring(*ring, now_ms)).collect();
        Some(lines?.join("\n"))
    }

    fn date(&self, day: jiff::civil::Date) -> String {
        let day = icu_calendar::Date::<Iso>::convert_from(day).to_calendar(Gregorian);
        self.date.format(&day).to_string()
    }

    /// « le garage, mardi 29 décembre à 11:00 (chaque jour). ». A sentence,
    /// with no dash: the model goes on from it, and would add to a list.
    fn ring(&self, Ring { reminder, at_ms }: Ring<'_>, now_ms: u64) -> Option<String> {
        let when = match at_ms {
            None => self.pick("already rung", "déjà sonné").to_owned(),
            Some(at_ms) => {
                let zone = &reminder.time_zone;
                let at = model::local(at_ms, zone).ok()?;
                self.moment(&at, &model::local(now_ms, zone).ok()?)
            }
        };
        let repeat = match reminder.repeat {
            Repeat::Once => String::new(),
            Repeat::Daily => self.pick(" (every day)", " (chaque jour)").to_owned(),
            Repeat::Monthly => self.pick(" (every month)", " (chaque mois)").to_owned(),
            Repeat::Yearly => self.pick(" (every year)", " (chaque année)").to_owned(),
            Repeat::Weekdays | Repeat::Weekly => {
                format!(
                    " ({} {})",
                    self.pick("every", "chaque"),
                    self.weekdays(reminder)?
                )
            }
        };
        Some(format!("{}, {when}{repeat}.", reminder.text))
    }

    /// `at` as said at `now`, in the same zone: the hour alone is today's.
    fn moment(&self, at: &ZonedDateTime, now: &ZonedDateTime) -> String {
        let input = DateTime::<Iso>::convert_from(at.datetime());
        if at.date() == now.date() {
            return self.time.format(&input.time).to_string();
        }
        let input = DateTime {
            date: input.date.to_calendar(Gregorian),
            time: input.time,
        };
        let formatter = if at.year() == now.year() {
            &self.day
        } else {
            &self.day_and_year
        };
        formatter.format(&input).to_string()
    }

    /// « lundi et jeudi »: the days it rings.
    fn weekdays(&self, reminder: &Reminder) -> Option<String> {
        let days: Vec<jiff::civil::Weekday> = match reminder.repeat {
            Repeat::Weekdays => jiff::civil::Weekday::Monday
                .cycle_forward()
                .take(5)
                .collect(),
            _ if reminder.days.is_empty() => vec![reminder.start().ok()?.weekday()],
            _ => reminder.days.iter().map(|day| (*day).into()).collect(),
        };
        let names = days
            .into_iter()
            .map(|day| self.weekday.format(&Weekday::convert_from(day)).to_string());
        Some(self.and.format(names).to_string())
    }
}

#[cfg(test)]
mod tests;
