//! A calculation worked out by `fend-core`, units included: the model never
//! counts in its head (JAR-567).
//!
//! `fend-core` reads `2349,90 * 2` as 469980, `1 250 / 7` as 1 × 250 / 7 and
//! `2349 + 20%` as 2349.2. What it would misread in silence is refused here,
//! with how to write it, and the model tries again.

use std::time::{Duration, Instant};

use fend_core::{Context, Interrupt, evaluate_with_interrupt};

/// Characters of a calculation at most, proposed: far above a spoken one.
const EXPRESSION_MAX: usize = 120;
/// Stack of the thread that calculates: `fend-core` calls itself at each
/// parenthesis or sign, and [`EXPRESSION_MAX`] of them overflow the usual 2 MiB.
const STACK_BYTES: usize = 64 * 1024 * 1024;
/// Characters of a result at most, proposed: past it, nobody reads it.
const RESULT_MAX: usize = 60;
/// Time a calculation may take, proposed: an ordinary one takes under 1 ms.
const TIME_MAX: Duration = Duration::from_secs(1);
/// Signs a calculation may hold beside letters, digits and spaces. The
/// others write functions and variables, which can call themselves for ever.
const SIGNS: &str = "+-*/^%().°×÷−'\"";

/// Why a calculation was not worked out, as the model reads it.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CalculationError {
    /// `2349,90` or `1 250`.
    #[error("write each number with a point and no space: 2349.90, 1250")]
    Number,
    /// `2349 + 20%`, whose meaning is not the one people give it.
    #[error("write a percentage as \"17% of 2349\"; to add 20%, write \"2349 * 1.2\"")]
    Percentage,
    /// A sign no calculation needs.
    #[error("{0:?} is not part of a calculation")]
    Sign(char),
    /// Over 120 characters, or 60 for its result.
    #[error("the calculation or its result is too long")]
    TooLong,
    /// What `fend-core` answered: a division by zero, an unknown unit, a
    /// currency (it has no rate), a calculation stopped after a second.
    #[error("not worked out: {0}")]
    Refused(String),
    /// The system gave no thread to calculate on.
    #[error("the calculation could not start")]
    NotStarted,
}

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
/// A [`CalculationError`] that says how to write it, or why it has no result.
pub fn calculate(expression: &str) -> Result<String, CalculationError> {
    check(expression)?;
    let result = std::thread::scope(|scope| {
        std::thread::Builder::new()
            .name("calculation".to_owned())
            .stack_size(STACK_BYTES)
            .spawn_scoped(scope, || evaluate(expression))
            .map_err(|_refused| CalculationError::NotStarted)?
            .join()
            .map_err(|_panic| CalculationError::Refused("the calculator failed".to_owned()))?
    })?;
    if result.chars().count() > RESULT_MAX {
        return Err(CalculationError::TooLong);
    }
    Ok(format!("{expression} = {result}"))
}

/// What `fend-core` answers, within [`TIME_MAX`].
fn evaluate(expression: &str) -> Result<String, CalculationError> {
    let deadline = Deadline(Instant::now() + TIME_MAX);
    let result = evaluate_with_interrupt(expression, &mut Context::new(), &deadline)
        .map_err(CalculationError::Refused)?;
    if result.output_is_empty() {
        return Err(CalculationError::Refused("nothing to calculate".to_owned()));
    }
    Ok(result.get_main_result().to_owned())
}

/// Refuses what `fend-core` would misread, or never finish.
fn check(expression: &str) -> Result<(), CalculationError> {
    if expression.chars().count() > EXPRESSION_MAX {
        return Err(CalculationError::TooLong);
    }
    let words: Vec<&str> = expression.split_whitespace().collect();
    let spaced = words.windows(2).any(|pair| {
        pair[0].ends_with(|c: char| c.is_ascii_digit())
            && pair[1].starts_with(|c: char| c.is_ascii_digit())
    });
    if spaced || expression.contains(',') {
        return Err(CalculationError::Number);
    }
    if let Some(sign) = expression
        .chars()
        .find(|&c| !c.is_alphanumeric() && !c.is_whitespace() && !SIGNS.contains(c))
    {
        return Err(CalculationError::Sign(sign));
    }
    let parts: Vec<&str> = expression.split('%').collect();
    let bare = parts.windows(2).any(|around| {
        around[0].trim_end().ends_with(|c: char| c.is_ascii_digit())
            && around[1].split_whitespace().next() != Some("of")
    });
    if bare {
        return Err(CalculationError::Percentage);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_units_and_divisions_are_exact() {
        for (expression, result) in [
            ("17% of 2349", "399.33"),
            ("17.5% of 2349.90", "411.2325"),
            ("2349 - 35% of 2349", "1526.85"),
            ("1250 / 7", "approx. 178.5714285714"),
            ("3 feet 5 inches to cm", "104.14 cm"),
            ("26 miles to km", "41.842944 km"),
            ("98 °F to °C", "approx. 36.6666666667 °C"),
            ("12 × 3 ÷ 4", "9"),
            ("0.1 + 0.2", "0.3"),
            ("15000 * 1.03^10", "20158.74569016182880735"),
        ] {
            assert_eq!(
                calculate(expression),
                Ok(format!("{expression} = {result}"))
            );
        }
    }

    #[test]
    fn a_number_written_the_french_way_is_refused_not_misread() {
        for expression in ["2349,90 * 2", "1 250 / 7", "1\u{202f}250 / 7", "1,250 / 7"] {
            assert_eq!(calculate(expression), Err(CalculationError::Number));
        }
    }

    #[test]
    fn a_percentage_of_nothing_is_refused_not_misread() {
        for expression in ["2349 + 20%", "(100% - 35%) * 89.90", "17 % * 2349"] {
            assert_eq!(calculate(expression), Err(CalculationError::Percentage));
        }
    }

    #[test]
    fn a_huge_calculation_stops_in_time() {
        for expression in ["9^9^9", "2^9^9^9", "10^1000000"] {
            let started = Instant::now();
            let _ended = calculate(expression);
            assert!(started.elapsed() < TIME_MAX * 3, "{expression}");
        }
        assert!(matches!(
            calculate("9^9^9"),
            Err(CalculationError::Refused(_))
        ));
        assert_eq!(calculate("10^300"), Err(CalculationError::TooLong));
    }

    #[test]
    fn no_calculation_fills_the_stack() {
        for (open, close) in [
            ("(", ")"),
            ("-", ""),
            ("2^", ""),
            ("sin ", ""),
            ("1/(", ")"),
        ] {
            let depth = EXPRESSION_MAX / (open.len() + close.len());
            let expression = format!(
                "{}1{}",
                open.repeat(depth.saturating_sub(1)),
                close.repeat(depth.saturating_sub(1))
            );
            assert_eq!(check(&expression), Ok(()), "{expression}");
            let _ended = calculate(&expression);
        }
        // A function that calls itself never starts.
        assert_eq!(
            calculate(r"(\x.x x)(\x.x x)"),
            Err(CalculationError::Sign('\\'))
        );
        for sign in ["x: x", "x = 5", "x => x", "1; 2", "@noapprox pi"] {
            assert!(
                matches!(calculate(sign), Err(CalculationError::Sign(_))),
                "{sign}"
            );
        }
    }

    #[test]
    fn what_has_no_result_is_an_error() {
        for expression in [
            "1 / 0",
            "100 USD to EUR",
            "3 kg to km",
            "bonjour",
            "",
            "12 +",
        ] {
            assert!(
                matches!(calculate(expression), Err(CalculationError::Refused(_))),
                "{expression:?}: {:?}",
                calculate(expression)
            );
        }
    }
}
