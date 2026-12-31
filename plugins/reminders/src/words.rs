//! The reminders' words in each of Jarvis's languages: what Jarvis says of
//! them, and the texts of the notices it rings, from the plugin's catalogues
//! (`texts/<lang>.ftl`, ADR-0175).

use std::sync::LazyLock;

use icu_calendar::types::Weekday;
use icu_calendar::{Gregorian, Iso};
use icu_datetime::fieldsets::{self, enums::CompositeDateTimeFieldSet};
use icu_datetime::input::DateTime;
use icu_datetime::{FixedCalendarDateTimeFormatter, NoCalendarFormatter};
use icu_list::ListFormatter;
use icu_list::options::ListFormatterOptions;
use icu_locale_core::Locale;
use jarvis_protocol::{Catalogues, HomeLine, HomeOpen, Lang, Localized, MessageArgs, Timestamp};
use jiff::ZonedDateTime;
use jiff_icu::ConvertFrom as _;

use crate::model::{self, Reminder, Repeat};
use crate::period::Period;
use crate::store::Next;
use crate::wanted::Ring;

type Dates<F> = FixedCalendarDateTimeFormatter<Gregorian, F>;

/// The plugin's catalogues, built into its program.
static CATALOGUES: LazyLock<Option<Catalogues>> =
    LazyLock::new(|| Catalogues::parse(Lang::ALL.map(|lang| (lang, source(lang)))).ok());

/// The catalogue of `lang`, built into the program.
const fn source(lang: Lang) -> &'static str {
    match lang {
        Lang::Fr => include_str!("../texts/fr.ftl"),
        Lang::En => include_str!("../texts/en.ftl"),
    }
}

/// The message `id` in `lang`; its id if the catalogues lack it, which the
/// tests of what is said refuse.
fn message(lang: Lang, id: &str, args: &MessageArgs<'_>) -> String {
    CATALOGUES
        .as_ref()
        .and_then(|catalogues| catalogues.format(lang, id, args).ok())
        .unwrap_or_else(|| id.to_owned())
}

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
        let locale: Locale = lang.code().parse().ok()?;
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

    /// The message `id`, which takes no value.
    fn word(&self, id: &str) -> String {
        message(self.lang, id, &MessageArgs::new())
    }

    /// « Other days: » before the reminders that ring on other days.
    pub(crate) fn other_days(&self) -> String {
        format!("{} ", self.word("other-days"))
    }

    /// « Noted: » before a new or changed reminder.
    pub(crate) fn noted(&self) -> String {
        format!("{} ", self.word("noted"))
    }

    /// « There is also: » before a reminder already there.
    pub(crate) fn also(&self) -> String {
        format!("{} ", self.word("also"))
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
            return Some(match days {
                None => self.word("none"),
                Some(Period { first, last }) if first == last => {
                    let date = self.date(first);
                    message(
                        self.lang,
                        "none-on",
                        &MessageArgs::new().text("date", &date),
                    )
                }
                Some(Period { first, last }) => {
                    let (first, last) = (self.date(first), self.date(last));
                    let args = MessageArgs::new().text("first", &first).text("last", &last);
                    message(self.lang, "none-between", &args)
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
            None => self.word("already-rung"),
            Some(at_ms) => {
                let zone = &reminder.time_zone;
                let at = model::local(at_ms, zone).ok()?;
                self.moment(&at, &model::local(now_ms, zone).ok()?)
            }
        };
        let repeat = match reminder.repeat {
            Repeat::Once => String::new(),
            Repeat::Daily => format!(" {}", self.word("every-day")),
            Repeat::Monthly => format!(" {}", self.word("every-month")),
            Repeat::Yearly => format!(" {}", self.word("every-year")),
            Repeat::Weekdays | Repeat::Weekly => {
                let days = self.weekdays(reminder)?;
                let args = MessageArgs::new().text("days", &days);
                format!(" {}", message(self.lang, "every-weekdays", &args))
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

/// The line under the clock of the reminder that rings first, in each
/// language: the moment as its marker, the reminder's text, its end at the
/// moment it rings and its window on a click.
pub(crate) fn home_line(next: &Next, now_ms: u64) -> Option<HomeLine> {
    let at = model::local(next.at_ms, &next.time_zone).ok()?;
    let now = model::local(now_ms, &next.time_zone).ok()?;
    let mut lead: Option<Localized> = None;
    for lang in Lang::ALL {
        let words = Words::new(lang)?;
        let moment = words.moment(&at, &now);
        lead = Some(match lead {
            None if lang == Lang::En => Localized::new(moment),
            None => Localized::new(Words::new(Lang::En)?.moment(&at, &now)).with(lang, moment),
            Some(lead) => lead.with(lang, moment),
        });
    }
    let lead = lead?;
    let mut text = Localized::new(next.text.clone());
    for lang in Lang::ALL {
        text = text.with(lang, next.text.clone());
    }
    Some(HomeLine {
        lead: Some(lead),
        text,
        until_ms: Some(Timestamp::new(next.at_ms)),
        open: Some(HomeOpen::Window),
    })
}

/// The text of the notice that rings `text`, ended by a period.
pub(crate) fn rings(text: &str) -> Localized {
    let end = if text.ends_with('.') { "" } else { "." };
    each(|lang| {
        let args = MessageArgs::new().text("text", text);
        format!("{}{end}", message(lang, "rings", &args))
    })
}

/// The label of the button that marks a reminder done.
pub(crate) fn done() -> Localized {
    each(|lang| message(lang, "done", &MessageArgs::new()))
}

/// The label of the button that postpones a reminder.
pub(crate) fn later() -> Localized {
    each(|lang| message(lang, "later", &MessageArgs::new()))
}

/// The notice sent once per episode when the scheduler cannot work out when a
/// reminder rings; carries no reminder text.
pub(crate) fn schedule_error() -> Localized {
    each(|lang| message(lang, "schedule-error", &MessageArgs::new()))
}

/// The notice sent once per episode when the reminders file cannot be saved;
/// carries no reminder text.
pub(crate) fn save_error() -> Localized {
    each(|lang| message(lang, "save-error", &MessageArgs::new()))
}

/// What `say` gives in every language of Jarvis.
fn each(say: impl Fn(Lang) -> String) -> Localized {
    Lang::ALL
        .into_iter()
        .fold(Localized::new(say(Lang::En)), |texts, lang| {
            texts.with(lang, say(lang))
        })
}
