//! A calculation worked out by `calculette`, units included: the model never
//! counts in its head (JAR-567).

mod refusal;
mod words;

use std::sync::LazyLock;

use calculette::{Answer, Notation};
use regex::Regex;

use crate::error::SystemError;

/// A number a model writes only when it copies the user's thousands: `3.500`
/// or `2,500`. `1.035` is a rate, and reads in one way.
static COPIED: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(r"\b[1-9]\d{0,2}(?:,\d{3}|\.\d\d0)\b"));

/// `+ 2:35`: added, a time can only be a duration, which ISO 8601 writes with
/// its units.
static ADDED: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(r"\+\s*(\d{1,2}):([0-5]\d)\b"));

/// The result of `expression`, such as « 17% of 2349 » or « 26 miles to km ».
///
/// # Errors
///
/// [`SystemError::Calculation`], which says how to write it or why it has no
/// result.
pub fn calculate(expression: &str) -> Result<String, SystemError> {
    let pattern = |of: &'static LazyLock<Result<Regex, regex::Error>>| {
        of.as_ref()
            .map_err(|error| SystemError::Calculation(error.to_string()))
    };
    let notation = if pattern(&COPIED)?.is_match(expression) {
        Notation::Strict
    } else {
        Notation::Point
    };
    let written = pattern(&ADDED)?.replace_all(expression, "+ $1 h $2 min");
    let answer = calculette::calculate(&written, notation, &words::WORDS)
        .map_err(|error| SystemError::Calculation(refusal::sentence(&error)))?;
    Ok(format!("{expression} {}", shown(&answer)))
}

/// `= 07:15 the next day`: a bare « +1 d » made the model add an hour.
fn shown(answer: &Answer) -> String {
    let sign = if answer.is_exact() { '=' } else { '≈' };
    let day = match answer.days() {
        0 => String::new(),
        1 => " the next day".into(),
        -1 => " the day before".into(),
        days @ 2.. => format!(" {days} days later"),
        days => format!(" {} days before", days.unsigned_abs()),
    };
    format!("{sign} {}{day}", answer.text())
}

#[cfg(test)]
mod tests;
