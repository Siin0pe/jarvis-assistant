//! A calculation worked out by `calculette`, units included: the model never
//! counts in its head (JAR-567).

mod refusal;

use std::sync::LazyLock;

use calculette::{Answer, Notation};
use regex::Regex;

use crate::error::SystemError;

/// `+ 2:35`: added, a time can only be a duration, which ISO 8601 writes with
/// its units.
static ADDED: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(r"\+\s*(\d{1,2}):([0-5]\d)\b"));

/// The result of `expression`, written in figures and symbols, such as
/// « 17% * 2349 » or « 26 mi → km ».
///
/// # Errors
///
/// [`SystemError::Calculation`], which says how to write it or why it has no
/// result.
pub fn calculate(expression: &str) -> Result<String, SystemError> {
    let added = ADDED
        .as_ref()
        .map_err(|error| SystemError::Calculation(error.to_string()))?;
    let written = added.replace_all(expression, "+ $1 h $2 min");
    let answer = calculette::calculate(&written, Notation::Point, &[])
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
