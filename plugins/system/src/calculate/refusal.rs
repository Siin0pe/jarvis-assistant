//! Why a calculation has no result, as the model reads it: `calculette` gives
//! a reason, never a sentence.

use calculette::{Error, Notation, Undefined, calculate};

/// `error` in a sentence, with how to write the calculation when it is known.
pub(super) fn sentence(error: &Error) -> String {
    match error {
        Error::Empty => "nothing to work out".into(),
        Error::TooLarge => "it is too large".into(),
        Error::Number(written) => format!("{written} is no number"),
        Error::Ambiguous(one, other) => {
            format!(
                "it reads in two ways: {} or {}",
                worked(one),
                worked(other)
            )
        }
        Error::Unknown(word) => format!(
            "unknown word: {word}; only figures, signs, unit symbols and → are read"
        ),
        Error::Unexpected(sign) => format!("unexpected {sign}"),
        Error::UnexpectedNumber => "a number is there with no sign before it".into(),
        Error::UnexpectedEnd => "its end is missing".into(),
        Error::TimeOfDay => "a time of day is no quantity: a duration is written 8 h 40 min, \
                             and the time between two of them 21:00 → 05:30"
            .into(),
        Error::Units(one, other) => format!(
            "{} and {} do not measure the same thing",
            measured(one),
            measured(other)
        ),
        Error::ExchangeRate => "there is no exchange rate here".into(),
        Error::Angle => "the angle has no unit: sin(30°) and sin(30 rad) are read".into(),
        Error::MissingSign(before) => format!("a sign is missing before {before}"),
        Error::Temperature => {
            "a temperature is a reading or a difference: a difference is worked out without its unit"
                .into()
        }
        Error::AlreadyDegrees => "it is in degrees already".into(),
        Error::Arguments(name, example) => format!("{name} is written like {example}"),
        Error::Date => "dates are not worked out here".into(),
        Error::Undefined(why) => format!("it has no result: {}", reason(*why)),
        Error::Imprecise => "too few of its digits are certain".into(),
        // The library may add reasons: its name for it is better than none.
        other => other.to_string(),
    }
}

/// `23:40/07:15 (= 7 h 35 min)`: with its result when it has one, or the model
/// picks a reading and counts in its head.
fn worked(reading: &str) -> String {
    calculate(reading, Notation::Point, &[]).map_or_else(
        // A copy: the reading as written is returned owned.
        |_not_whole| reading.to_owned(),
        |answer| format!("{reading} ({answer})"),
    )
}

/// `unit`, empty for a number alone.
fn measured(unit: &str) -> &str {
    if unit.is_empty() { "a number" } else { unit }
}

fn reason(why: Undefined) -> String {
    match why {
        Undefined::DivisionByZero => "a division by zero",
        Undefined::PowerOfNegative => "a power of a negative number",
        Undefined::RootOfNegative => "the root of a negative number",
        Undefined::LogarithmOfNegative => "a logarithm is of a positive number",
        Undefined::FactorialOfPart => "a factorial is of a whole number",
        Undefined::ArcOutOfRange => "a sine or cosine is between -1 and 1",
        Undefined::TangentOfRightAngle => "the tangent of 90°",
        Undefined::PowerOfUnit => "this power of a unit",
        Undefined::BelowAbsoluteZero => "it is below the absolute zero",
        Undefined::NotAFraction => "it is not a fraction",
        Undefined::AnotherDay => "this time is on another day",
        other => return format!("{other:?}"),
    }
    .into()
}
