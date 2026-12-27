//! The day the user's words name, if any.

use super::words::{fold, split};

mod en;
mod fr;

/// A day the request must name too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Day {
    Tomorrow,
    AfterTomorrow,
}

/// Words that name a day, a weekday, a month or a multi-day period, in French
/// and English. « aujourd » comes from « aujourd'hui » once split on `'`;
/// « week » also covers « week-end » once split on `-`; « an » is left out so
/// the English article in « in an hour » never counts as a day.
const DAY_WORDS: &[&str] = &[
    // Relative days and multi-day periods, French.
    "demain",
    "aujourd",
    "jour",
    "jours",
    "journée",
    "journee",
    "journées",
    "journees",
    "semaine",
    "semaines",
    "mois",
    "ans",
    "année",
    "annee",
    "années",
    "annees",
    // Relative days and multi-day periods, English (and « week-end »).
    "today",
    "tomorrow",
    "day",
    "days",
    "week",
    "weeks",
    "weekend",
    "weekends",
    "weekday",
    "weekdays",
    "month",
    "months",
    "year",
    "years",
    // Weekdays, French.
    "lundi",
    "lundis",
    "mardi",
    "mardis",
    "mercredi",
    "mercredis",
    "jeudi",
    "jeudis",
    "vendredi",
    "vendredis",
    "samedi",
    "samedis",
    "dimanche",
    "dimanches",
    // Weekdays, English.
    "monday",
    "mondays",
    "tuesday",
    "tuesdays",
    "wednesday",
    "wednesdays",
    "thursday",
    "thursdays",
    "friday",
    "fridays",
    "saturday",
    "saturdays",
    "sunday",
    "sundays",
    // Months, French.
    "janvier",
    "février",
    "fevrier",
    "mars",
    "avril",
    "mai",
    "juin",
    "juillet",
    "août",
    "aout",
    "septembre",
    "octobre",
    "novembre",
    "décembre",
    "decembre",
    // Months, English.
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// Words of another moment than now, which the days leave out.
const OTHER_TIMES: &[&str] = &[
    "veille",
    "lendemain",
    "matin",
    "matinée",
    "midi",
    "après",
    "apres",
    "soir",
    "soirée",
    "nuit",
    "minuit",
    "morning",
    "noon",
    "afternoon",
    "evening",
    "night",
    "tonight",
    "midnight",
    "noël",
    "noel",
    "christmas",
    "prochain",
    "prochaine",
    "next",
    "later",
];

/// Whether `words` contains at least one day, weekday, month or multi-day word.
pub(super) fn names_a_day(words: &[&str]) -> bool {
    words.iter().any(|word| DAY_WORDS.contains(word))
        || words.windows(2).any(|pair| pair == ["un", "an"])
}

/// Words before a day that make it come back, in French and English.
const EACH: &[&str] = &["tous", "toutes", "chaque", "every", "each"];

/// Whether a normalized text names days that come back: « tous les lundis ».
pub(super) fn comes_back(text: &str) -> bool {
    let words = split(text);
    names_a_day(&words) && words.iter().any(|word| EACH.contains(word))
}

/// Whether a normalized text names a day that is not today.
pub(super) fn names_a_day_but_today(text: &str) -> bool {
    names_a_day(&but_today(text))
}

/// Whether a normalized text names another day than `today`, the day of the
/// month, or a part of a day.
pub(super) fn names_another_time(text: &str, today: i8) -> bool {
    let words = but_today(text);
    if words.iter().any(|word| OTHER_TIMES.contains(word)) {
        return true;
    }
    // « Jeudi 24 décembre », written by the model for no day at all.
    let is_today = words.iter().any(|word| word.parse() == Ok(today));
    !is_today
        && (names_a_day(&words)
            || words
                .iter()
                .any(|word| word.starts_with(|first: char| first.is_ascii_digit())))
}

/// The words of `text` without those of today.
fn but_today(text: &str) -> Vec<&str> {
    let words = split(text);
    let mut others = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let this_day = *word == "jour" && at > 0 && words[at - 1] == "ce";
        if !this_day && !["aujourd", "today"].contains(word) {
            others.push(*word);
        }
    }
    others
}

/// Whether `text` names `day`. A punctuation mark ends an expression:
/// « après, demain » is tomorrow.
pub(crate) fn names(text: &str, day: Day) -> bool {
    text.to_lowercase()
        .split([',', '.', ';', ':', '!', '?', '…', '\n'])
        .any(|clause| {
            let mut before = ["", ""];
            clause
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .any(|word| {
                    let found = day_of(before, word);
                    before = [before[1], word];
                    found == Some(day)
                })
        })
}

/// Whether `word`, lower case, is tomorrow.
pub(super) fn is_tomorrow(word: &str) -> bool {
    fr::TOMORROW.contains(&word) || en::TOMORROW.contains(&word)
}

/// The words of `text` that count from another day than today: « la veille »,
/// « le lendemain », « deux jours avant ».
pub(crate) fn from_another(text: &str) -> Option<String> {
    let text = fold(text);
    let words = split(&text);
    words.iter().enumerate().find_map(|(at, word)| {
        let before = at.checked_sub(1).map_or("", |before| words[before]);
        if fr::is_beside_another(before, word) {
            return Some(format!("{before} {word}").trim_start().to_owned());
        }
        let after = &words[at + 1..];
        let counts = fr::SPANS.contains(word) && fr::counts_from_another(after)
            || en::SPANS.contains(word) && en::counts_from_another(after);
        counts.then(|| format!("{word} {}", after[0]))
    })
}

/// The day `word` names after the two words `before` it. The words of both
/// languages combine: « après tomorrow » is the day after.
fn day_of(before: [&str; 2], word: &str) -> Option<Day> {
    if fr::DAY_AFTER_TOMORROW.contains(&word) || en::DAY_AFTER_TOMORROW.contains(&word) {
        return Some(Day::AfterTomorrow);
    }
    let next = is_tomorrow(word) || fr::NEXT_DAY.contains(&word) || en::NEXT_DAY.contains(&word);
    if !next {
        return None;
    }
    if fr::puts_off_a_day(before) || en::puts_off_a_day(before) {
        Some(Day::AfterTomorrow)
    } else {
        Some(Day::Tomorrow)
    }
}

#[cfg(test)]
mod tests {
    use super::{from_another, names_another_time};

    #[test]
    fn today_is_no_other_day() {
        for text in [
            "",
            "aujourd'hui",
            "ce jour",
            "jeudi 24 décembre",
            "2026-12-24",
            "stp",
        ] {
            assert!(!names_another_time(text, 24), "{text}");
        }
        for text in ["demain", "ce soir", "le 25", "vendredi", "2026-12-25"] {
            assert!(names_another_time(text, 24), "{text}");
        }
    }

    #[test]
    fn a_day_that_counts_from_another_is_told_from_today() {
        for (text, words) in [
            (
                "j'ai un vol le 3, rappelle-moi la veille à 18h",
                "la veille",
            ),
            ("l'avant-veille", "avant veille"),
            ("Le lendemain", "le lendemain"),
            ("deux jours avant", "jours avant"),
            ("une semaine après", "semaine apres"),
            ("le jour d'avant", "jour d"),
            ("trois jours plus tard", "jours plus"),
            ("the day before at 6", "day before"),
            ("two days later", "days later"),
        ] {
            assert_eq!(from_another(text).as_deref(), Some(words), "{text}");
        }
        for text in [
            "demain à 9 h",
            "après-demain",
            "avant-hier",
            "the day after tomorrow",
            "dans deux jours à 9 h",
            "une heure avant",
            "demain à 9h de mettre le PC en veille",
        ] {
            assert_eq!(from_another(text), None, "{text}");
        }
    }
}
