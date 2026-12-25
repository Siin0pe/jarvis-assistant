//! A calculation worked out by `fend-core`, units included: the model never
//! counts in its head (JAR-567).

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use fend_core::{Context, CustomUnitAttribute, Interrupt, evaluate_with_interrupt};
use regex::{Captures, Regex, RegexSet};

use crate::error::SystemError;

/// What `fend-core` reads as something else than its writer meant, or for
/// ever, and what the model is told to write instead. From its manual:
/// <https://github.com/printfn/fend/blob/main/documentation/chapters/expressions.md>.
const REFUSED: [(&str, &str); 7] = [
    // Read again at each parenthesis inside another: 2 s for 18 of them.
    // Eight in all is simpler to count, and enough.
    (r"(?s)^.{121}|(\(.*){9}", "too long: do it in several calls"),
    // A comma separates thousands, and `1 250/7` is 1 + 250/7.
    (r",|\d\s+\d|\d\.\d*\.", NUMBERS),
    (r"\d{4}-\d\d-\d\d", "it does not count between dates"),
    (
        r"\d\s*%\s*([^\so]|$)",
        "write \"17% of 2349\"; to add 20%, write \"2349 * 1.2\"",
    ),
    // A degree is an angle.
    (r"(?i)\bdeg(ree)?s?\s+[cfk]", "write \"20 °C to °F\""),
    // Read in radians.
    (
        r"(?i)\b(sin|cos|tan)[\s(]*[\d.][\d.\s+*/-]*(\)|$)|\ba(rc)?(sin|cos|tan)[^t]*$",
        "write the angle's unit: \"sin(30°)\", \"asin(0.5) to degrees\"",
    ),
    // Functions and variables, which can call themselves for ever.
    (
        r#"[^\w\s+*/^%().°×÷−'"!-]"#,
        "a sign is not part of a calculation",
    ),
];
static WRITTEN_WRONG: LazyLock<Result<RegexSet, regex::Error>> =
    LazyLock::new(|| RegexSet::new(REFUSED.map(|(pattern, _)| pattern)));

/// What a number not read is told.
const NUMBERS: &str = "write numbers with one point and no space: 2349.90, 1250000";
/// A number whose thousands may be apart. `1 250`, `1.250.000` and `350.000`
/// are joined, since a small model often asks the user instead of writing them
/// again; `1.250` alone is one and a quarter.
static THOUSANDS: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(r"\b\d{1,3}(?:(?:\.\d{3})+|(?:\s\d{3})+)\b"));

/// What a quantity is divided by, unit included: `fend-core` reads
/// `437 km / 5 hours` as `(437 km / 5) * hours`. A word after a number is its
/// unit, but for `to`, `in`, `as` and the `e` of `1e5`.
static DIVISOR: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    let unit =
        r"(?:[b-df-hj-su-z°]|a[a-rt-z]|t[a-np-z]|(?:in|to)[a-z])[a-z]*(?:/[a-z]+)?(?:\^?\d\b)?";
    Regex::new(&format!(
        r"(?i)([a-z)][\^\d]*\s*(?:/|÷|\bper\b)\s*)((?:[\d.]+\s*{unit}\s*)+)"
    ))
});

/// Units the model writes in French, although asked for English.
const FRENCH: [(&str, &str, &str); 10] = [
    ("seconde", "secondes", "second"),
    ("heure", "heures", "hour"),
    ("jour", "jours", "day"),
    ("semaine", "semaines", "week"),
    ("livre", "livres", "pound"),
    ("once", "onces", "ounce"),
    ("pouce", "pouces", "inch"),
    ("pied", "pieds", "foot"),
    ("tasse", "tasses", "cup"),
    ("degré", "degrés", "degree"),
];

/// Characters of a result at most, proposed: past it, nobody reads it.
const RESULT_MAX: usize = 60;
/// Time a calculation may take, proposed: an ordinary one takes under 1 ms.
const TIME_MAX: Duration = Duration::from_secs(1);
/// Stack of the thread that calculates: `fend-core` calls itself at each
/// sign, and 120 of them overflow the usual 2 MiB.
const STACK_BYTES: usize = 64 * 1024 * 1024;

/// The time at which a calculation is stopped.
struct Deadline(Instant);

impl Interrupt for Deadline {
    fn should_interrupt(&self) -> bool {
        Instant::now() >= self.0
    }
}

/// The result of `expression`, such as « 17% of 2349 » or « 26 miles to km ».
///
/// # Errors
///
/// [`SystemError::Calculation`], which says how to write it or why it has no
/// result.
pub fn calculate(expression: &str) -> Result<String, SystemError> {
    let refused = |why: &str| SystemError::Calculation(why.to_owned());
    let broken = |error: &regex::Error| refused(&error.to_string());
    let thousands = THOUSANDS.as_ref().map_err(broken)?;
    let joined = thousands.replace_all(expression, |number: &Captures<'_>| {
        let number = &number[0];
        if number.matches('.').count() == 1 && !number.ends_with(".000") {
            return number.to_owned();
        }
        number.replace(|c: char| !c.is_ascii_digit(), "")
    });
    // Beside `1.250.000`, `1.035` is a decimal or a thousand: nobody can tell.
    if joined != expression && thousands.is_match(&joined) {
        return Err(refused(NUMBERS));
    }
    let expression = joined;
    let wrong = WRITTEN_WRONG.as_ref().map_err(broken)?;
    if let Some(rule) = wrong.matches(&expression).iter().next() {
        return Err(refused(REFUSED[rule].1));
    }
    let divisor = DIVISOR.as_ref().map_err(broken)?;
    let expression = divisor.replace_all(&expression, "$1($2)");
    let mut context = Context::new();
    for (one, many, english) in FRENCH {
        context.define_custom_unit_v1(one, many, english, &CustomUnitAttribute::Alias);
    }
    let deadline = Deadline(Instant::now() + TIME_MAX);
    let result = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn_scoped(scope, || {
                evaluate_with_interrupt(&expression, &mut context, &deadline)
            })
            .map_err(|error| refused(&error.to_string()))?
            .join()
            .map_err(|_panic| refused("the calculator failed"))?
            .map_err(SystemError::Calculation)
    })?;
    match result.get_main_result() {
        "" => Err(refused("nothing to calculate")),
        result if result.chars().count() > RESULT_MAX => Err(refused("the result is too long")),
        result => Ok(format!("{expression} = {result}")),
    }
}

#[cfg(test)]
mod tests;
