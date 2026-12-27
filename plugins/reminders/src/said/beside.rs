//! What stands beside the hour in the words of `timeSaid`: a day, « demain à
//! 9 h », or nothing more.

use super::named_day::{self, NamedDay};
use super::next_time::HOURS;
use super::words::fold;

/// The most words that say one day: « le jeudi 31 décembre 2026 après-midi ».
pub(super) const LONGEST: usize = 7;

/// What the words of an hour say.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Beside {
    /// An hour alone, or nothing.
    Hour,
    /// An hour and one day.
    Day(NamedDay),
    /// Something else too: « à 18 h que j'ai rendez-vous demain à 9 h », « la
    /// veille à 18 h », « demain ou lundi ».
    More,
}

/// What `text` says, every word of it being understood.
pub(super) fn read(text: &str) -> Beside {
    let text = fold(text);
    let words = named_day::split(&text);
    let days = longest_days(&words);
    let Some((before, day, after)) = days.first().copied() else {
        return if is_an_hour(&words) {
            Beside::Hour
        } else {
            Beside::More
        };
    };
    // "9:30 January 3": the 30th or the 3rd. « Le 3 et le 5 janvier »: both.
    let several = days.iter().any(|(_, other, _)| *other != day)
        || [before, after]
            .into_iter()
            .any(|side| !longest_days(side).is_empty());
    if several || ![before, after].into_iter().all(is_an_hour) {
        return Beside::More;
    }
    Beside::Day(day)
}

/// A day, with the words before and after it.
type Split<'a, 'b> = (&'b [&'a str], NamedDay, &'b [&'a str]);

/// The longest runs of `words` that say a day.
fn longest_days<'a, 'b>(words: &'b [&'a str]) -> Vec<Split<'a, 'b>> {
    (1..=LONGEST.min(words.len()))
        .rev()
        .map(|length| {
            (0..=words.len() - length)
                .filter_map(|start| {
                    let (before, rest) = words.split_at(start);
                    let (said, after) = rest.split_at(length);
                    Some((before, named_day::read(&said.join(" "))?, after))
                })
                .collect::<Vec<_>>()
        })
        .find(|days| !days.is_empty())
        .unwrap_or_default()
}

/// Whether `words`, on one side of a day, are none or a whole hour. « Le 9
/// heures » and « dans un mois et demi » leave a part of one.
fn is_an_hour(words: &[&str]) -> bool {
    let (Some(first), Some(last)) = (words.first(), words.last()) else {
        return true;
    };
    !GOES_ON.contains(first)
        && !LEADS_ON.contains(last)
        && words.iter().enumerate().all(|(at, word)| {
            // « Trois heures de l'après-midi », and not « 24 heures après »
            let afternoon = *word == "apres" && words.get(at + 1) == Some(&"midi");
            afternoon
                || word.starts_with(|first: char| first.is_ascii_digit()) && !word.contains('/')
                || [HOURS, WORDS, GOES_ON, LEADS_ON]
                    .iter()
                    .any(|known| known.contains(word))
        })
}

/// Words that go on with an hour already begun.
const GOES_ON: &[&str] = &[
    "h", "heure", "heures", "demie", "demi", "quart", "am", "pm", "m", "p", "o", "clock", "past",
    "et",
];

/// Words that announce more.
const LEADS_ON: &[&str] = &[
    "a", "vers", "pour", "moins", "du", "de", "l", "le", "at", "around", "in", "the", "to", "et",
];

/// The other words of an hour, but its number.
const WORDS: &[&str] = &[
    "zero",
    "trente",
    "quarante",
    "cinquante",
    "thirty",
    "fifteen",
    "forty",
    "fifty",
    "midi",
    "minuit",
    "matin",
    "soir",
    "pile",
    "precises",
    "noon",
    "midnight",
    "morning",
    "afternoon",
    "evening",
    "sharp",
    "stp",
];

#[cfg(test)]
mod tests {
    use super::super::named_day::{NamedDay, Span};
    use super::{Beside, read};

    #[test]
    fn an_hour_alone_is_told_from_an_hour_and_more() {
        for said in [
            "",
            "à 9 h",
            "9h30",
            "18:00",
            "à midi",
            "à neuf heures et demie du matin",
            "à trois heures et quart de l'après-midi",
            "à 18h pile",
            "à 18h précises",
            "at 9 a.m.",
            "at nine thirty",
            "at half past nine in the evening",
        ] {
            assert_eq!(read(said), Beside::Hour, "{said}");
        }
        for said in [
            "ce soir à 20h",
            "la veille à 18h",
            "24 heures avant",
            "24 heures après",
            "à 9h le mois prochain",
            "à 9h en 2028",
            "dans dix minutes",
        ] {
            assert_eq!(read(said), Beside::More, "{said}");
        }
    }

    #[test]
    fn a_day_is_found_beside_its_hour_only() {
        let tomorrow = NamedDay::FromToday(1, Span::Days);
        let date = |day, month| NamedDay::Date {
            day,
            month,
            year: None,
        };
        for (said, day) in [
            ("demain à 9 h", tomorrow),
            ("à 9h demain", tomorrow),
            ("demain à trois heures de l'après-midi", tomorrow),
            ("demain après-midi à 3h", tomorrow),
            ("LE 2 FÉVRIER à 8 h", date(2, Some(2))),
            ("à midi pour le 3 janvier", date(3, Some(1))),
            ("le 20 sept à 9h", date(20, Some(9))),
            ("le 3 à 9h", date(3, None)),
            ("at 9:30 on January 3", date(3, Some(1))),
            ("vendredi neuf heures", NamedDay::Weekday),
        ] {
            assert_eq!(read(said), Beside::Day(day), "{said}");
        }
        for said in [
            "à 18h que j'ai rendez-vous demain à 9h",
            "la réunion de demain à 9h",
            "avant demain midi",
            "demain ou lundi à 9 h",
            "demain à 9h, lundi à 10h",
            "demain à 20h, euh non, ce soir",
            "tous les 3 janvier à midi",
            "le 9 heures",
            "le 3 et le 5 janvier à 9h",
            "3 et 5 janvier à 9h",
            "le 3 à 9h le 5 janvier",
            "à 9h 3/1",
            "at 9:30 January 3",
            "à 9h le 28 du mois prochain",
            "à 9h le premier lundi de janvier",
            "à 8h dans un mois et demi",
            "lundi dans deux semaines à 9h",
            "a week tomorrow at 9 am",
            "at 9 am a week from tomorrow",
            "January 3 twenty twenty eight at 9 a.m.",
        ] {
            assert_eq!(read(said), Beside::More, "{said}");
        }
    }
}
