//! A calculation worked out by `fend-core`, units included: the model never
//! counts in its head (JAR-567).

use std::sync::LazyLock;
use std::time::{Duration, Instant};

use fend_core::{Context, CustomUnitAttribute, Interrupt, evaluate_with_interrupt};
use regex::{Captures, Regex, RegexSet};
use rust_decimal::{Decimal, RoundingStrategy};

use crate::error::SystemError;

/// What `fend-core` reads as something else than its writer meant, or for
/// ever, and what the model is told to write instead. From its manual:
/// <https://github.com/printfn/fend/blob/main/documentation/chapters/expressions.md>.
const REFUSED: [(&str, &str); 9] = [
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
    // `100 / 10%` comes first.
    (
        r"[/÷]\s*[\d.]+\s*%\s*of\b",
        "write what it is divided by between parentheses: \"100 / (10% of 355)\"",
    ),
    // A degree is an angle.
    (r"(?i)\bd[eé]g\w*\s+[cfk]", "write \"20 °C to °F\""),
    // Read in radians.
    (
        r"(?i)\b(sin|cos|tan)[\s(]*[\d.][\d.\s+*/-]*(\)|$)|\ba(rc)?(sin|cos|tan)[^t]*$",
        "write the angle's unit: \"sin(30°)\", \"asin(0.5) to degrees\"",
    ),
    // `twenty five` is 20 * 5: <https://github.com/printfn/fend/issues/277>.
    (
        r"(?i)\b(twen|thir|for|fif|six|seven|eigh|nine)ty|\b(hundred|thousand)\b",
        "write the numbers in digits: \"25\"",
    ),
    // `4!!` is (4!)!. Functions and variables, which can call themselves for ever.
    (
        r#"[^\w\s+*/^%().°×÷−'"!-]|!\s*!"#,
        "a sign is not part of a calculation",
    ),
];
static WRITTEN_WRONG: LazyLock<Result<RegexSet, regex::Error>> =
    LazyLock::new(|| RegexSet::new(REFUSED.map(|(pattern, _)| pattern)));

/// What a number not read is told.
const NUMBERS: &str = "write numbers with one point and no space: 2349.90, 1250000";
/// A number whose thousands may be apart. `1 250` and `1.250.000` are joined,
/// since a small model often asks the user instead of writing them again;
/// `1.035` alone has decimals, and `3.500` alone nobody can tell.
static THOUSANDS: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(r"\b\d{1,3}(?:(?:\.\d{3})+|(?:\s\d{3})+)\b"));

/// A quantity in two units or more, `3 hours 45 minutes`: one number for what
/// multiplies or divides it, which `fend-core` does not read.
static COMPOUND: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    let part = r"[\d.]+\s*(?:weeks?|semaines?|days?|jours?|h|hours?|heures?|min|minutes?|s|sec|seconde?s?|ft|foot|feet|pieds?|inch|inches|pouces?|lbs?|pounds?|livres?|oz|ounces?|onces?)";
    Regex::new(&format!(r"(?i)\b{part}(?:\s*{part})+\b"))
});

/// What a quantity is divided by, unit included: `fend-core` reads
/// `437 km / 5 hours` as `(437 km / 5) * hours`. A word after a number is its
/// unit, but for `to`, `in`, `as` and the `e` of `1e5`.
static DIVISOR: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    let unit = r"(?:[b-df-hj-su-z°]|a[a-rt-z]|t[a-np-z]|(?:in|to)[a-z])[a-z]*(?:/[a-z]+)*";
    let quantity = format!(r"[\d.]+\s*{unit}(?:\^-?\d+|\d\b)?");
    Regex::new(&format!(
        r"(?i)([a-z)][\^\d-]*\s*(?:/|÷|\bper\b)\s*)({quantity})"
    ))
});

/// A number of digits asked for: left out, the result is rounded here.
static DIGITS: LazyLock<Result<Regex, regex::Error>> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*\b(?:to|in|as)\s+\d+\s*(?:dp|sf|decimal places?|significant figures?)\b")
});
/// A number of a result that has decimals.
static DECIMALS: LazyLock<Result<Regex, regex::Error>> =
    LazyLock::new(|| Regex::new(r"(approx\. )?(-?\d+\.\d+)"));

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

/// Decimals asked of `fend-core`, whose last one may be wrong: it writes 11 for
/// `10.008 to 2 dp`, the carry skipping the zeros. Enough that rounding to
/// [`DIGITS_MAX`] never sees it.
const EXACT: &str = " to 25 dp";
/// Decimals of a result at most, or significant digits below 1.
const DIGITS_MAX: u32 = 10;
/// Decimals past which `fend-core` is not exact: its sines are `f64`.
const NOISE: u32 = 15;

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
    let numbers = || {
        thousands
            .find_iter(expression)
            .map(|number| number.as_str())
    };
    let one_point = |number: &str| number.matches('.').count() == 1;
    let apart = numbers().any(|number| !one_point(number));
    // Beside `1.250.000`, `350.000` has thousands and `1.035` may have. Alone,
    // nobody writes the last zero of 3.500, but a model that copies 3 500.
    let unsure = numbers().find(|number| {
        one_point(number)
            && if apart {
                !number.ends_with(".000")
            } else {
                number.ends_with('0') && !number.starts_with('0')
            }
    });
    let expression = if apart {
        thousands.replace_all(expression, |number: &Captures<'_>| {
            number[0].replace(|c: char| !c.is_ascii_digit(), "")
        })
    } else {
        expression.into()
    };
    // `fend-core` reads « en » as exanewtons.
    let expression = expression.replace(" en ", " to ");
    let wrong = WRITTEN_WRONG.as_ref().map_err(broken)?;
    if let Some(rule) = wrong.matches(&expression).iter().next() {
        return Err(refused(REFUSED[rule].1));
    }
    if let Some(number) = unsure {
        let whole = number.replace('.', "");
        let decimal = if apart {
            format!("{number}0")
        } else {
            number
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        };
        return Err(refused(&format!(
            "{number} is not clear: if the user wrote it with a point, it is {whole}, as in \
             French: write {whole}; if with a comma, write {decimal}"
        )));
    }
    let digits = DIGITS.as_ref().map_err(broken)?;
    let expression = digits.replace_all(&expression, "");
    let compound = COMPOUND.as_ref().map_err(broken)?;
    let expression = compound.replace_all(&expression, "($0)");
    let divisor = DIVISOR.as_ref().map_err(broken)?;
    let expression = divisor.replace_all(&expression, "$1($2)");
    let asked = if expression.trim_end().ends_with("fraction") {
        expression.to_string()
    } else {
        format!("{expression}{EXACT}")
    };
    let mut context = Context::new();
    for (one, many, english) in FRENCH {
        context.define_custom_unit_v1(one, many, english, &CustomUnitAttribute::Alias);
    }
    let deadline = Deadline(Instant::now() + TIME_MAX);
    let result = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .stack_size(STACK_BYTES)
            .spawn_scoped(scope, || {
                evaluate_with_interrupt(&asked, &mut context, &deadline)
            })
            .map_err(|error| refused(&error.to_string()))?
            .join()
            .map_err(|_panic| refused("the calculator failed"))?
            .map_err(SystemError::Calculation)
    })?;
    let decimals = DECIMALS.as_ref().map_err(broken)?;
    let result = decimals.replace_all(result.get_main_result(), rounded);
    match result.as_ref() {
        "" => Err(refused("nothing to calculate")),
        result if result.chars().count() > RESULT_MAX => Err(refused("the result is too long")),
        result => Ok(format!("{expression} = {result}")),
    }
}

/// The number of a result, rounded half up, and marked when it is not exact.
/// One too large for [`Decimal`] stays as it is.
fn rounded(number: &Captures<'_>) -> String {
    let Ok(exact) = number[2].parse::<Decimal>() else {
        return number[0].to_owned();
    };
    let half_up = RoundingStrategy::MidpointAwayFromZero;
    let short = if exact.abs() < Decimal::ONE {
        exact
            .round_dp_with_strategy(NOISE, half_up)
            .round_sf_with_strategy(DIGITS_MAX, half_up)
            .unwrap_or(exact)
    } else {
        exact.round_dp_with_strategy(DIGITS_MAX, half_up)
    };
    let approx = number.get(1).is_some() || short != exact;
    format!(
        "{}{}",
        if approx { "approx. " } else { "" },
        short.normalize()
    )
}

#[cfg(test)]
mod tests;
