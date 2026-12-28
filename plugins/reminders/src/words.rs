//! The reminders' words in each of Jarvis's languages: what Jarvis says of
//! them, and the texts of the notices it rings.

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
use crate::wanted::Ring;

type Dates<F> = FixedCalendarDateTimeFormatter<Gregorian, F>;

/// What writes a reminder in one language.
pub(crate) struct Words {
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
    /// The words of `lang`, with its date, list and time formatters.
    pub(crate) fn new(lang: Lang) -> Option<Self> {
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

    /// « Other days: » before the reminders that ring on other days.
    pub(crate) fn other_days(&self) -> &'static str {
        self.pick("Other days: ", "Autres jours : ")
    }

    /// « Noted: » before a new or changed reminder.
    pub(crate) fn noted(&self) -> &'static str {
        self.pick("Noted: ", "C'est noté : ")
    }

    /// « There is also: » before a reminder already there.
    pub(crate) fn also(&self) -> &'static str {
        self.pick("There is also: ", "Il y a aussi : ")
    }

    /// `rings`, in the order given, as said at `now_ms`, or that nothing rings
    /// in the `days` asked about, which are said.
    pub(crate) fn list(
        &self,
        rings: &[Ring<'_>],
        days: Option<Period>,
        now_ms: u64,
    ) -> Option<String> {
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
    pub(crate) fn ring(&self, Ring { reminder, at_ms }: Ring<'_>, now_ms: u64) -> Option<String> {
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
    pub(crate) fn moment(&self, at: &ZonedDateTime, now: &ZonedDateTime) -> String {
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

/// The text of the notice that rings `text`, ended by a period.
pub(crate) fn rings(text: &str) -> Localized {
    let end = if text.ends_with('.') { "" } else { "." };
    each(|lang| match lang {
        Lang::En => format!("Reminder: {text}{end}"),
        Lang::Fr => format!("Rappel : {text}{end}"),
    })
}

/// The label of the button that marks a reminder done.
pub(crate) fn done() -> Localized {
    each(|lang| match lang {
        Lang::En => "Done".to_owned(),
        Lang::Fr => "C'est fait".to_owned(),
    })
}

/// The label of the button that postpones a reminder.
pub(crate) fn later() -> Localized {
    each(|lang| match lang {
        Lang::En => "Later".to_owned(),
        Lang::Fr => "Plus tard".to_owned(),
    })
}

/// The notice sent once per episode when the scheduler cannot work out when a
/// reminder rings; carries no reminder text.
pub(crate) fn schedule_error() -> Localized {
    each(|lang| match lang {
        Lang::En => "A reminder could not be read: some reminders may not ring.".to_owned(),
        Lang::Fr => {
            "Un rappel n'a pas pu être lu : certains rappels risquent de ne pas sonner.".to_owned()
        }
    })
}

/// The notice sent once per episode when the reminders file cannot be saved;
/// carries no reminder text.
pub(crate) fn save_error() -> Localized {
    each(|lang| {
        let text = match lang {
            Lang::En => {
                "The reminders could not be saved: a reminder may ring again at the next start."
            }
            Lang::Fr => {
                "Les rappels n'ont pas pu être enregistrés : un rappel risque de sonner à nouveau au prochain démarrage."
            }
        };
        text.to_owned()
    })
}

fn each(say: impl Fn(Lang) -> String) -> Localized {
    Localized {
        en: say(Lang::En),
        fr: say(Lang::Fr),
    }
}
