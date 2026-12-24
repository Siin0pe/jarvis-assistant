//! A delay the user said, « dans dix minutes », « une heure et demie »: read
//! by code, so the reminder rings that long after now and not at the date the
//! model worked out (JAR-526).

use jiff::civil::DateTime;
use jiff::{SignedDuration, ToSpan as _, ZonedDateTime};
use text2num::{Language, replace_numbers_in_text};

/// Words that say a delay counts from now, before it: « dans », « d'ici ».
const FROM_NOW: &[&str] = &["dans", "in", "ici", "within", "pendant"];

/// Words that make hours a delay for a timer: « un minuteur de deux heures ».
const LENGTHS: &[&str] = &["d", "de", "of", "sur", "to", "encore", "environ", "about"];

/// Words that may stand before a delay or an hour of the clock, and tell
/// nothing of which it is. After the delay, they say what it is for.
const PURPOSE: &[&str] = &["pour", "for"];

/// Words that announce an hour of the clock, and a delay only when what
/// follows is not hours: « un minuteur à dix minutes ».
const CLOCK: &[&str] = &["à", "at"];

/// What may follow a delay and says it counts from now.
const NOW_TAILS: &[&[&str]] = &[
    &["à", "partir", "de", "maintenant"],
    &["à", "compter", "de", "maintenant"],
    &["dès", "maintenant"],
    &["maintenant"],
    &["from", "now"],
    &["starting", "now"],
    &["right", "now"],
    &["tout", "de", "suite"],
    &["now"],
];

/// What may follow a delay and says nothing.
const POLITE_TAILS: &[&[&str]] = &[
    &["s", "il", "te", "plaît"],
    &["s", "il", "vous", "plaît"],
    &["please"],
];

/// The names of a timer.
const TIMERS: &[&str] = &[
    "minuteur",
    "minuterie",
    "chrono",
    "chronomètre",
    "timer",
    "countdown",
];

/// Words that may stand before the name of a timer, « un » written « 1 » once
/// the numbers are digits. Anything else there may
/// be when it starts: « à 18 h, un minuteur de dix minutes ».
const BEFORE_TIMER: &[&str] = &[
    "1", "un", "une", "le", "la", "mon", "ma", "petit", "nouveau", "a", "the", "my", "new", "mets",
    "met", "moi", "lance", "démarre", "set", "start",
];

/// The longest number read: a delay past a year is a date.
const LONGEST: i64 = 9_999;

/// What the user's words say of a delay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Delay {
    /// This long, from now.
    Of(SignedDuration),
    /// This long for a timer, or an hour of the clock: « 18 h 30 ».
    OrClock(SignedDuration),
    /// A number and no unit: « dans dix », « dix ».
    NoUnit,
}

/// A unit of time under a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Hour,
    Minute,
    Second,
}

impl Unit {
    fn of(word: &str) -> Option<Self> {
        match word {
            "h" | "hr" | "hrs" | "heure" | "heures" | "hour" | "hours" => Some(Self::Hour),
            "m" | "min" | "mins" | "mn" | "minute" | "minutes" => Some(Self::Minute),
            "s" | "sec" | "secs" | "seconde" | "secondes" | "second" | "seconds" => {
                Some(Self::Second)
            }
            _ => None,
        }
    }

    const fn seconds(self) -> i64 {
        match self {
            Self::Hour => 3_600,
            Self::Minute => 60,
            Self::Second => 1,
        }
    }
}

/// Whether `text`, normalized, names a timer: « un minuteur de dix minutes »,
/// « ten minute timer », and not « acheter un minuteur ».
pub(super) fn names_a_timer(text: &str) -> bool {
    let text = replace_numbers_in_text(&one_name(text), &Language::english(), 0.0);
    words(&text)
        .iter()
        .map(String::as_str)
        .find(|word| {
            !BEFORE_TIMER.contains(word) && Unit::of(word).is_none() && digits(word).is_none()
        })
        .is_some_and(|word| TIMERS.contains(&word))
}

/// The delay that `said`, normalized, gives, whole, or `None` when it says
/// anything else. A `timer` counts a delay where a reminder may give an hour.
pub(super) fn read(said: &str, timer: bool) -> Option<Delay> {
    let said = one_name(said);
    [Language::french(), Language::english()]
        .iter()
        .find_map(|language| {
            let words = words(&replace_numbers_in_text(&said, language, 0.0));
            let words: Vec<&str> = words.iter().map(String::as_str).collect();
            read_words(&words, timer)
        })
}

/// `text` with the timer's name of three words as one.
fn one_name(text: &str) -> String {
    text.replace("compte à rebours", "minuteur")
}

/// [`read`], on words whose numbers are digits.
fn read_words(words: &[&str], timer: bool) -> Option<Delay> {
    let mut rest = words;
    let mut from_now = false;
    for tail in POLITE_TAILS.iter().chain(NOW_TAILS) {
        if let Some(before) = rest.strip_suffix(*tail) {
            rest = before;
            from_now |= NOW_TAILS.contains(tail);
        }
    }
    let mut timer = timer;
    if let Some(at) = rest.iter().position(|word| TIMERS.contains(word)) {
        let (before, after) = (&rest[..at], &rest[at + 1..]);
        timer = true;
        rest = if before.iter().all(|word| BEFORE_TIMER.contains(word)) {
            after
        } else if after.is_empty() {
            // « a 10 minute timer »
            match before {
                ["a" | "the" | "my", number, ..] if digits(number).is_some() => &before[1..],
                _ => before,
            }
        } else {
            return None;
        };
    }
    let mut clock = false;
    let mut announced = false;
    while let [first, after @ ..] = rest {
        if FROM_NOW.contains(first) {
            from_now = true;
        } else if CLOCK.contains(first) {
            clock = true;
        } else if LENGTHS.contains(first) {
            from_now |= timer;
        } else if !PURPOSE.contains(first) {
            break;
        }
        announced = true;
        rest = after;
    }
    // « dix minutes pour les pâtes »
    if let Some(at) = rest.iter().position(|word| PURPOSE.contains(word)) {
        rest = &rest[..at];
    }
    if let [lone] = rest
        && digits(lone).is_some()
    {
        // « Rappelle-moi à dix », « pour dix » may be ten o'clock.
        return (timer || from_now || !announced).then_some(Delay::NoUnit);
    }
    let (seconds, hours) = sum(rest)?;
    if seconds == 0 || hours && clock {
        return None;
    }
    let delay = SignedDuration::from_secs(seconds);
    Some(if hours && !from_now {
        Delay::OrClock(delay)
    } else {
        Delay::Of(delay)
    })
}

/// Whether `delay`, read as an hour of the clock, is the one of `at`, today at
/// `now`: « 18 h 30 » for a date at 18:30, « six heures » for one at 18:00. A
/// timer never ends tomorrow at « two », for « deux heures ».
pub(super) fn is_the_clock_of(delay: SignedDuration, at: DateTime, now: DateTime) -> bool {
    let minutes = i64::from(at.hour()) * 60 + i64::from(at.minute());
    let said = delay.as_mins();
    at.date() == now.date()
        && said < 24 * 60
        && (said == minutes || said < 12 * 60 && said + 12 * 60 == minutes)
}

/// The seconds `words` add up to, and whether they may be an hour of the
/// clock (« huit heures trente »); `None` when a word is no part of a length.
fn sum(words: &[&str]) -> Option<(i64, bool)> {
    let mut rest = words;
    let mut seconds = 0;
    let mut last: Option<Unit> = None;
    let mut of_the_clock = false;
    while !rest.is_empty() {
        if last.is_some()
            && let ["et" | "and", after @ ..] = rest
        {
            rest = after;
        }
        if let Some((part, after)) = fraction(rest, last) {
            seconds += part;
            rest = after;
            // « une demi-heure » is no hour of the clock, « une heure et
            // demie » may be one.
            last = last.or(Some(Unit::Minute));
            continue;
        }
        let [number, after @ ..] = rest else {
            return None;
        };
        let number = count(number)?;
        let (unit, half, after) = match after {
            ["and", "a", "half", unit, after @ ..] => (Unit::of(unit)?, true, after),
            [unit, after @ ..] if Unit::of(unit).is_some() => (Unit::of(unit)?, false, after),
            // « une heure trente », « 2 minutes 30 »: the next unit, unsaid.
            [] => match last {
                Some(Unit::Hour) => (Unit::Minute, false, after),
                Some(Unit::Minute) => (Unit::Second, false, after),
                Some(Unit::Second) | None => return None,
            },
            _ => return None,
        };
        of_the_clock |= unit == Unit::Hour && !half;
        seconds += number * unit.seconds();
        if half {
            seconds += unit.seconds() / 2;
        }
        last = Some(unit);
        rest = after;
    }
    Some((seconds, of_the_clock))
}

/// The seconds of a half or of quarters at the start of `words`, with what
/// follows: of the unit it names (« trois quarts d'heure », « half an
/// hour »), or of `last` when it names none (« une heure et demie »).
fn fraction<'a>(words: &'a [&'a str], last: Option<Unit>) -> Option<(i64, &'a [&'a str])> {
    let (parts, after) = match words {
        [
            number,
            "quart" | "quarts" | "quarter" | "quarters",
            after @ ..,
        ] => (count(number)?, after),
        ["quart" | "quarter", after @ ..] => (1, after),
        [
            "un" | "une" | "a" | "an" | "1",
            "demi" | "demie" | "half",
            after @ ..,
        ]
        | ["demi" | "demie" | "half", after @ ..] => (2, after),
        _ => return None,
    };
    let named = match after {
        ["of", "an" | "a", unit, after @ ..]
        | ["d" | "de" | "an" | "a" | "of", unit, after @ ..] => {
            Unit::of(unit).map(|unit| (unit, after))
        }
        [unit, after @ ..] => Unit::of(unit).map(|unit| (unit, after)),
        [] => None,
    };
    let (unit, after) = named.or_else(|| last.map(|unit| (unit, after)))?;
    Some((parts * unit.seconds() / 4, after))
}

/// A number written in digits, or an article that counts for one.
fn count(word: &str) -> Option<i64> {
    match word {
        "un" | "une" | "a" | "an" => Some(1),
        _ => digits(word),
    }
}

/// A number written in digits, up to [`LONGEST`].
fn digits(word: &str) -> Option<i64> {
    word.parse().ok().filter(|number| *number <= LONGEST)
}

/// The words of `text`; a number stands apart from the unit written against
/// it (« 1h30 »), and a decimal number stays whole, which no number is.
fn words(text: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut last = ' ';
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        let decimal = matches!(letter, '.' | ',')
            && last.is_ascii_digit()
            && letters.peek().is_some_and(char::is_ascii_digit);
        if letter.is_alphanumeric() || decimal {
            match words.last_mut() {
                Some(word)
                    if decimal
                        || matches!(last, '.' | ',')
                        || last.is_alphanumeric()
                            && last.is_ascii_digit() == letter.is_ascii_digit() =>
                {
                    word.push(letter);
                }
                _ => words.push(letter.to_string()),
            }
            last = letter;
        } else {
            last = ' ';
        }
    }
    words
}

/// The moment `delay` after `now`, to the second.
pub(super) fn after(now: &ZonedDateTime, delay: SignedDuration) -> Option<ZonedDateTime> {
    let at = now.checked_add(delay).ok()?;
    at.checked_sub(i64::from(at.subsec_nanosecond()).nanoseconds())
        .ok()
}

#[cfg(test)]
mod tests {
    use jiff::SignedDuration;

    use super::{Delay, is_the_clock_of, names_a_timer, read};

    fn of(seconds: i64) -> Delay {
        Delay::Of(SignedDuration::from_secs(seconds))
    }

    #[test]
    fn a_delay_is_read_in_french_and_in_english() {
        for (said, expected) in [
            ("dans dix minutes", 600),
            ("dix minutes", 600),
            ("10 minutes à partir de maintenant", 600),
            ("de 10min", 600),
            ("un minuteur de dix minutes", 600),
            ("d'ici vingt et une minutes", 21 * 60),
            ("90 secondes", 90),
            ("quatre-vingt-dix secondes", 90),
            ("deux minutes trente", 150),
            ("une minute et demie", 90),
            ("dans une heure", 3_600),
            ("dans une heure et demie", 5_400),
            ("dans une heure et quart", 4_500),
            ("dans 1h30", 5_400),
            ("dans deux heures et dix minutes", 7_800),
            ("dans 30 heures", 108_000),
            ("une demi-heure", 1_800),
            ("dans un quart d'heure", 900),
            ("trois quarts d'heure", 2_700),
            ("in ten minutes", 600),
            ("ten minutes from now", 600),
            ("in an hour and a half", 5_400),
            ("in one and a half hours", 5_400),
            ("half an hour", 1_800),
            ("in a quarter of an hour", 900),
            ("a 5-minute timer", 300),
            ("a timer for ten minutes", 600),
            ("compte à rebours de dix minutes", 600),
            ("un minuteur d'une heure", 3_600),
            ("mets un minuteur de dix minutes s'il te plaît", 600),
            ("sur dix minutes", 600),
            ("encore dix minutes", 600),
            ("à dix minutes", 600),
            ("5 m", 300),
            ("dix minutes tout de suite", 600),
            ("dix minutes pour les pâtes", 600),
            ("de deux heures", 7_200),
        ] {
            assert_eq!(read(said, true), Some(of(expected)), "{said}");
        }
    }

    #[test]
    fn an_hour_alone_may_be_one_of_the_clock() {
        for (said, seconds) in [
            ("une heure", 3_600),
            ("pour deux heures", 7_200),
            ("1h30", 5_400),
            ("18 h 30", 66_600),
        ] {
            let delay = SignedDuration::from_secs(seconds);
            assert_eq!(read(said, true), Some(Delay::OrClock(delay)), "{said}");
            assert_eq!(read(said, false), Some(Delay::OrClock(delay)), "{said}");
        }
        let at = |hour, minute| jiff::civil::date(2026, 12, 24).at(hour, minute, 0, 0);
        let hours = SignedDuration::from_hours;
        let now = at(16, 12);
        assert!(is_the_clock_of(hours(18), at(18, 0), now));
        assert!(is_the_clock_of(hours(6), at(18, 0), now));
        assert!(!is_the_clock_of(hours(6), at(18, 30), now));
        assert!(!is_the_clock_of(hours(30), at(6, 0), now));
        let tomorrow = at(2, 0).tomorrow().unwrap();
        assert!(!is_the_clock_of(hours(2), tomorrow, now));
    }

    #[test]
    fn a_number_alone_has_no_unit() {
        for said in [
            "dans dix",
            "in 10",
            "un minuteur de dix",
            "pendant dix",
            "dix",
        ] {
            assert_eq!(read(said, false), Some(Delay::NoUnit), "{said}");
        }
        // « Rappelle-moi pour dix » may be ten o'clock.
        for said in ["pour dix", "à dix"] {
            assert_eq!(read(said, false), None, "{said}");
            assert_eq!(read(said, true), Some(Delay::NoUnit), "{said}");
        }
    }

    #[test]
    fn anything_else_is_no_delay() {
        for said in [
            "",
            "à dix heures",
            "à 9 h",
            "midi",
            "une heure avant",
            "dix minutes avant midi",
            "dix minutes à 18 h",
            "dix minutes dans une heure",
            "à 18 h un minuteur de dix minutes",
            "dans une heure, un minuteur de dix minutes",
            "at 6 pm, a timer for ten minutes",
            "dans trois jours",
            "dans 1,5 heure",
            "dans zéro minute",
            "dans dix dix minutes",
            "dans 99999 minutes",
            "demain dans une heure",
        ] {
            for timer in [false, true] {
                assert_eq!(read(said, timer), None, "{said}, {timer}");
            }
        }
    }

    #[test]
    fn a_timer_is_named_first() {
        assert!(names_a_timer("minuteur"));
        assert!(names_a_timer("un minuteur de dix minutes"));
        assert!(names_a_timer("timer for the pasta"));
        assert!(names_a_timer("ten minute timer"));
        assert!(names_a_timer("petit minuteur"));
        assert!(names_a_timer("compte à rebours"));
        assert!(!names_a_timer("acheter un minuteur"));
        assert!(!names_a_timer("les pâtes"));
    }

    #[test]
    fn a_delay_ends_that_long_after_now_to_the_second() {
        // 24 December 2026, 16:12:27.4 in Paris.
        let now = jiff::civil::date(2026, 12, 24)
            .at(16, 12, 27, 400_000_000)
            .in_tz("Europe/Paris")
            .unwrap();
        let at = super::after(&now, SignedDuration::from_mins(10)).unwrap();
        assert_eq!(at.datetime().to_string(), "2026-12-24T16:22:27");
    }
}
