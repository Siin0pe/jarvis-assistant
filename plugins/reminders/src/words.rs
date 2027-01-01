//! The reminders' words in each of Jarvis's languages: their moments, and the
//! texts of the notices they ring, from the plugin's catalogues
//! (`texts/<lang>.ftl`, ADR-0248).

use std::sync::LazyLock;

use icu_calendar::{Gregorian, Iso};
use icu_datetime::fieldsets::{self, enums::CompositeDateTimeFieldSet};
use icu_datetime::input::DateTime;
use icu_datetime::{FixedCalendarDateTimeFormatter, NoCalendarFormatter};
use icu_locale_core::Locale;
use jarvis_protocol::{Catalogues, HomeLine, HomeOpen, Lang, Localized, MessageArgs, Timestamp};
use jiff::ZonedDateTime;
use jiff_icu::ConvertFrom as _;

use crate::model;
use crate::store::Next;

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

/// What writes a reminder's moment in one language.
pub(crate) struct Words {
    /// « 14:05 », « 2:05 PM ».
    time: NoCalendarFormatter<fieldsets::T>,
    /// « mardi 29 décembre à 14:05 ».
    day: Dates<CompositeDateTimeFieldSet>,
    /// The same, with its year.
    day_and_year: Dates<CompositeDateTimeFieldSet>,
}

impl Words {
    /// The words of `lang`, with its date and time formatters.
    pub(crate) fn new(lang: Lang) -> Option<Self> {
        let locale: Locale = lang.code().parse().ok()?;
        let day = fieldsets::MDE::long().with_time_hm();
        let day_and_year = fieldsets::YMDE::long().with_time_hm();
        Some(Self {
            time: NoCalendarFormatter::try_new((&locale).into(), fieldsets::T::hm()).ok()?,
            day: Dates::try_new((&locale).into(), day).ok()?.cast_into_fset(),
            day_and_year: Dates::try_new((&locale).into(), day_and_year)
                .ok()?
                .cast_into_fset(),
        })
    }

    /// `at` as said at `now`, in the same zone: the hour alone is today's.
    pub(crate) fn moment(&self, at: &ZonedDateTime, now: &ZonedDateTime) -> String {
        if at.date() == now.date() {
            let input = DateTime::<Iso>::convert_from(at.datetime());
            return self.time.format(&input.time).to_string();
        }
        self.dated(at, now)
    }

    /// `at` with its day, today's included: a receipt is read again later.
    pub(crate) fn dated(&self, at: &ZonedDateTime, now: &ZonedDateTime) -> String {
        let input = DateTime::<Iso>::convert_from(at.datetime());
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
