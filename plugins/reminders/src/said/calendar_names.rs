//! The names of the months and weekdays, from CLDR through ICU (ADR-0166), in
//! each of Jarvis's languages.

use std::sync::LazyLock;

use icu_calendar::{Gregorian, Iso};
use icu_datetime::FixedCalendarDateTimeFormatter;
use icu_datetime::fieldsets::{E, M};
use icu_locale_core::Locale;
use jiff::ToSpan as _;
use jiff::civil::{Date, Weekday, date};
use jiff_icu::ConvertFrom as _;

use super::words::fold;
use super::{en, fr};
use crate::heard::heard;

heard! {
    /// The languages whose names are read.
    LOCALES: Locale;
    /// Short names people write that CLDR does not give, folded: « fév ».
    TYPED_MONTHS: (&'static str, i8);
}

static NAMES: LazyLock<Names> = LazyLock::new(Names::read);

/// The month `word`, folded, names in full or in short, from 1 to 12.
pub(super) fn month(word: &str) -> Option<i8> {
    let known = NAMES.months.iter().map(|(name, month)| (&**name, *month));
    known
        .chain(TYPED_MONTHS.iter().copied())
        .find_map(|(name, month)| (name == word).then_some(month))
}

/// The weekday `word`, folded, names in full. The short names are other words
/// too: « mon », « jeu ».
pub(super) fn weekday(word: &str) -> Option<Weekday> {
    let (_, day) = NAMES.weekdays.iter().find(|(name, _)| name == word)?;
    Some(*day)
}

/// The names, folded.
struct Names {
    months: Vec<(String, i8)>,
    weekdays: Vec<(String, Weekday)>,
}

impl Names {
    fn read() -> Self {
        // A year that starts on a Monday, and its first seven days.
        let start = date(2018, 1, 1);
        let days: Vec<Date> = start.series(1.day()).take(7).collect();
        let firsts: Vec<Date> = start.series(1.month()).take(12).collect();
        let short_days = written(&days, |locale, day| {
            Some(
                Dates::try_new(locale.into(), E::short())
                    .ok()?
                    .format(day)
                    .to_string(),
            )
        });
        let months = [M::long(), M::medium()].into_iter().flat_map(|length| {
            written(&firsts, move |locale, day| {
                Some(
                    Dates::try_new(locale.into(), length)
                        .ok()?
                        .format(day)
                        .to_string(),
                )
            })
        });
        let weekdays = written(&days, |locale, day| {
            Some(
                Dates::try_new(locale.into(), E::long())
                    .ok()?
                    .format(day)
                    .to_string(),
            )
        });
        Self {
            // « Mar » is March in English, and « mardi » in French.
            months: months
                .filter(|(name, _)| !short_days.iter().any(|(day, _)| day == name))
                .map(|(name, first)| (name, first.month()))
                .collect(),
            weekdays: weekdays
                .into_iter()
                .map(|(name, day)| (name, day.weekday()))
                .collect(),
        }
    }
}

type Dates<F> = FixedCalendarDateTimeFormatter<Gregorian, F>;

/// The name `write` gives each of `dates` in each language, folded, with no
/// final dot. One it cannot write is not understood in the user's words.
fn written(
    dates: &[Date],
    write: impl Fn(&Locale, &icu_calendar::Date<Gregorian>) -> Option<String>,
) -> Vec<(String, Date)> {
    let mut names = Vec::new();
    for locale in LOCALES.iter() {
        for date in dates {
            let day = icu_calendar::Date::<Iso>::convert_from(*date).to_calendar(Gregorian);
            if let Some(name) = write(locale, &day) {
                names.push((fold(name.trim_end_matches('.')), *date));
            }
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use jiff::civil::Weekday;

    use super::{NAMES, month, weekday};

    #[test]
    fn a_month_is_named_in_full_or_in_short_in_each_language() {
        for (names, number) in [
            ("janvier janv january jan", 1),
            ("fevrier fevr fev february feb", 2),
            ("mars march", 3),
            ("avril avr april apr", 4),
            ("mai may", 5),
            ("juin june jun", 6),
            ("juillet juil july jul", 7),
            ("aout august aug", 8),
            ("septembre sept september sep", 9),
            ("octobre oct october", 10),
            ("novembre nov november", 11),
            ("decembre dec december", 12),
        ] {
            for name in names.split(' ') {
                assert_eq!(month(name), Some(number), "{name}");
            }
        }
        for other in ["mar", "lundi", "demain", ""] {
            assert_eq!(month(other), None, "{other}");
        }
    }

    #[test]
    fn a_weekday_is_named_in_full_only() {
        assert_eq!(NAMES.weekdays.len(), 14);
        for (name, day) in [
            ("lundi", Weekday::Monday),
            ("dimanche", Weekday::Sunday),
            ("monday", Weekday::Monday),
            ("sunday", Weekday::Sunday),
        ] {
            assert_eq!(weekday(name), Some(day), "{name}");
        }
        for other in ["mon", "jeu", "lun", "janvier"] {
            assert_eq!(weekday(other), None, "{other}");
        }
    }
}
