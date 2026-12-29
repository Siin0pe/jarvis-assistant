//! What one word is worth in a length of time.

use std::sync::LazyLock;

use strsim::osa_distance;

use super::{en, fr};
use crate::heard::heard;

/// The longest number read: a length past a year is a date.
const LONGEST: u64 = 9_999;

/// The shortest word read in spite of a typing mistake: a shorter one is too
/// close to others.
const SHORTEST_MISTYPED: usize = 5;

heard! {
    /// Articles that count for one.
    pub(super) ONE_ARTICLES: &'static str;
    /// The names of « hours », those of five letters read with a typing mistake.
    HOURS_NAMES: &'static str;
    /// The names of « minutes », those of five letters read with a typing mistake.
    MINUTES_NAMES: &'static str;
    /// The names of « seconds », those of five letters read with a typing mistake.
    SECONDS_NAMES: &'static str;
}

/// A unit of time under a day, the shortest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Unit {
    /// « Secondes ».
    Second,
    /// « Minutes ».
    Minute,
    /// « Heures ».
    Hour,
}

/// The names of the units, the longest unit first.
static UNITS: LazyLock<[(Unit, &[&str]); 3]> = LazyLock::new(|| {
    [
        (Unit::Hour, HOURS_NAMES.as_slice()),
        (Unit::Minute, MINUTES_NAMES.as_slice()),
        (Unit::Second, SECONDS_NAMES.as_slice()),
    ]
});

heard! {
    english_first;
    /// How many a collective name counts, each read with a typing mistake too.
    /// English first: « dozene » is a "dozen" before it is a « dizene ».
    COLLECTIVES: (&'static str, u64);
}

impl Unit {
    /// The unit `word`, in lowercase, names: « minutes », « min », and with one
    /// typing mistake « minuttes », « munites ».
    #[must_use]
    pub(crate) fn of(word: &str) -> Option<Self> {
        UNITS
            .iter()
            .find(|(_, names)| names.contains(&word))
            .or_else(|| {
                UNITS
                    .iter()
                    .find(|(_, names)| names.iter().any(|name| is_mistyped(word, name)))
            })
            .map(|(unit, _)| *unit)
    }

    /// How many seconds the unit lasts.
    pub(super) const fn seconds(self) -> u64 {
        match self {
            Self::Hour => 3_600,
            Self::Minute => 60,
            Self::Second => 1,
        }
    }
}

/// Whether `word` is `name` with one letter wrong, missing or added, or with
/// its letters in another order. The first letter is always right, which
/// tells "hours" from « fours » and « trentaine » from « centaine ».
fn is_mistyped(word: &str, name: &str) -> bool {
    let long = |word: &str| word.chars().count() >= SHORTEST_MISTYPED;
    let sorted = |word: &str| {
        let mut letters: Vec<char> = word.chars().collect();
        letters.sort_unstable();
        letters
    };
    long(word)
        && long(name)
        && word.chars().next() == name.chars().next()
        && (osa_distance(word, name) <= 1 || sorted(word) == sorted(name))
}

/// How many a collective name counts: « une dizaine de minutes ».
pub(super) fn collective(word: &str) -> Option<u64> {
    COLLECTIVES
        .iter()
        .find(|(name, _)| word == *name || is_mistyped(word, name))
        .map(|(_, count)| *count)
}

/// A number written in digits, or an article that counts for one.
pub(super) fn count(word: &str) -> Option<u64> {
    if ONE_ARTICLES.contains(&word) {
        Some(1)
    } else {
        digits(word)
    }
}

/// A number written in digits, up to [`LONGEST`].
pub(super) fn digits(word: &str) -> Option<u64> {
    word.parse().ok().filter(|number| *number <= LONGEST)
}

/// The seconds in a decimal number of `unit`: « 1,5 heure ». Only quarters
/// and halves: « 5,10 minutes » may be a range, « 1.500 » fifteen hundred.
pub(super) fn decimal(word: &str, unit: Unit) -> Option<u64> {
    let (whole, part) = word.split_once([',', '.'])?;
    let quarters = match part {
        "25" => 1,
        "5" | "50" => 2,
        "75" => 3,
        _ => return None,
    };
    Some((digits(whole)? * 4 + quarters) * unit.seconds() / 4)
}

#[cfg(test)]
mod tests {
    use super::{Unit, collective, decimal};

    #[test]
    fn a_unit_is_read_with_one_typing_mistake() {
        for (word, unit) in [
            ("minuttes", Unit::Minute),
            ("munites", Unit::Minute),
            ("minuts", Unit::Minute),
            ("mns", Unit::Minute),
            ("heurs", Unit::Hour),
            ("eures", Unit::Hour),
            ("secndes", Unit::Second),
        ] {
            assert_eq!(Unit::of(word), Some(unit), "{word}");
        }
        for word in [
            "minuteur", "minuit", "four", "fours", "cours", "leurs", "jours", "seul", "mois",
        ] {
            assert_eq!(Unit::of(word), None, "{word}");
        }
    }

    #[test]
    fn a_collective_name_is_not_taken_for_another() {
        assert_eq!(collective("dixaine"), Some(10));
        assert_eq!(collective("douzaine"), Some(12));
        assert_eq!(collective("trentaine"), Some(30));
        assert_eq!(collective("centaine"), Some(100));
        assert_eq!(collective("semaine"), None);
    }

    #[test]
    fn a_mistyped_english_collective_keeps_its_count() {
        assert_eq!(collective("dozene"), Some(12));
    }

    #[test]
    fn a_decimal_number_gives_its_seconds() {
        assert_eq!(decimal("1,5", Unit::Hour), Some(5_400));
        assert_eq!(decimal("0.25", Unit::Hour), Some(900));
        for word in ["5,10", "7,8", "1.500", "1,2,5"] {
            assert_eq!(decimal(word, Unit::Minute), None, "{word}");
        }
    }
}
