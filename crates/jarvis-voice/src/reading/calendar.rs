//! Dates and times read out: « 13/12/2026 », « 2026-12-13 », « 14h30 »,
//! « 2:30 pm ».

use jarvis_protocol::Lang;

use super::pieces::{Piece, gap, mark, number, word};
use super::spell::{Gender, cardinal, ordinal, year};

const MONTHS_FR: [&str; 12] = [
    "janvier",
    "février",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
];

pub(super) const MONTHS_EN: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// « 13/12/2026 », « 13/12 » and « 13/12/26 » in French, « 2026-12-13 »
/// in both languages. A date without a year needs a two-digit day and
/// month: « 3/4 » is a fraction, not « trois avril ».
pub(super) fn date(p: &[Piece], i: usize, lang: Lang) -> Option<(String, usize)> {
    let (first, sep, second) = (number(p, i)?, mark(p, i + 1)?, number(p, i + 2)?);
    let (day, month, year_value, next) = match sep {
        '-' if first.text.len() == 4 && second.text.len() == 2 => {
            if mark(p, i + 3) != Some(sep) {
                return None;
            }
            let last = number(p, i + 4).filter(|last| last.text.len() == 2)?;
            (
                last.plain(2)?,
                second.plain(2)?,
                Some(first.plain(4)?),
                i + 5,
            )
        }
        '/' if matches!(lang, Lang::Fr) => {
            let (year_value, next) = if mark(p, i + 3) == Some(sep) {
                let last = number(p, i + 4)?;
                let value = match last.text.len() {
                    4 => last.plain(4)?,
                    2 => 2000 + last.plain(2)?,
                    _ => return None,
                };
                (Some(value), i + 5)
            } else {
                if first.text.len() != 2 || second.text.len() != 2 {
                    return None;
                }
                (None, i + 3)
            };
            (first.plain(2)?, second.plain(2)?, year_value, next)
        }
        _ => return None,
    };
    if !(1..=31).contains(&day) {
        return None;
    }
    let month = usize::try_from(month).ok()?.checked_sub(1)?;
    let said = match lang {
        Lang::Fr => {
            let mut said = format!("{} {}", ordinal_or_cardinal_day(day), MONTHS_FR.get(month)?);
            if let Some(value) = year_value {
                said.push(' ');
                said.push_str(&year(value, lang));
            }
            said
        }
        Lang::En => format!(
            "{} {} {}",
            MONTHS_EN.get(month)?,
            ordinal(day, lang),
            year(year_value?, lang)
        ),
    };
    Some((said, next))
}

/// A French day of the month: « premier », then the cardinal.
fn ordinal_or_cardinal_day(day: u64) -> String {
    if day == 1 {
        "premier".to_owned()
    } else {
        cardinal(day, Lang::Fr, Gender::Masculine)
    }
}

/// « 14h30 », « 14 h 30 », « 14:30 », « 2:30 pm », « 3 pm ».
pub(super) fn time(p: &[Piece], i: usize, lang: Lang) -> Option<(String, usize)> {
    let hours = number(p, i)?.plain(2)?;
    let (minutes, next) = if mark(p, i + 1) == Some(':') {
        let minutes = number(p, i + 2).filter(|m| m.text.len() == 2)?;
        (Some(minutes.plain(2)?), i + 3)
    } else if matches!(lang, Lang::Fr) {
        let h = gap(p, i + 1);
        if word(p, h)? != "h" {
            return None;
        }
        let at = gap(p, h + 1);
        let minutes = number(p, at).filter(|m| m.text.len() == 2)?;
        (Some(minutes.plain(2)?), at + 1)
    } else {
        (None, i + 1)
    };
    if hours > 23 || minutes.is_some_and(|m| m > 59) || mark(p, next) == Some(':') {
        return None;
    }
    match lang {
        Lang::Fr => {
            let minutes = minutes?;
            let mut said = cardinal(hours, lang, Gender::Feminine);
            said.push_str(if hours < 2 { " heure" } else { " heures" });
            if minutes > 0 {
                said.push(' ');
                said.push_str(&cardinal(minutes, lang, Gender::Feminine));
            }
            Some((said, next))
        }
        Lang::En => english_time(p, hours, minutes, next),
    }
}

/// An English time, its « am » or « pm » read as letters, as the text
/// normalization of NVIDIA's `NeMo` reads them (« two thirty p m »).
fn english_time(
    p: &[Piece],
    hours: u64,
    minutes: Option<u64>,
    next: usize,
) -> Option<(String, usize)> {
    let after = gap(p, next);
    let meridiem = word(p, after).and_then(|w| match w.to_ascii_lowercase().as_str() {
        "am" => Some("a m"),
        "pm" => Some("p m"),
        _ => None,
    });
    if minutes.is_none() && (meridiem.is_none() || hours > 12) {
        return None;
    }
    let mut said = cardinal(hours, Lang::En, Gender::Masculine);
    if let Some(minutes) = minutes {
        match minutes {
            0 if meridiem.is_some() => {}
            0 if hours <= 12 => said.push_str(" o'clock"),
            0 => said.push_str(" hundred"),
            1..=9 => {
                said.push_str(" oh ");
                said.push_str(&cardinal(minutes, Lang::En, Gender::Masculine));
            }
            _ => {
                said.push(' ');
                said.push_str(&cardinal(minutes, Lang::En, Gender::Masculine));
            }
        }
    }
    match meridiem {
        Some(letters) => {
            said.push(' ');
            said.push_str(letters);
            Some((said, after + 1))
        }
        None => Some((said, next)),
    }
}
