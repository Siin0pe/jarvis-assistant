use super::{calculate, words};

#[test]
fn a_calculation_is_given_with_its_result() {
    for (expression, result) in [
        ("17.5% of 2349.90", "17.5% of 2349.90 = 411.2325"),
        ("2349 + 20%", "2349 + 20% = 2818.8"),
        ("1250 / 7", "1250 / 7 ≈ 178.5714285714"),
        ("882.03 / 6 to 2 dp", "882.03 / 6 to 2 dp = 147.01"),
        ("437 km / 5 hours", "437 km / 5 hours = 87.4 km/h"),
        ("3 hours 45 minutes * 2", "3 hours 45 minutes * 2 = 7.5 h"),
        ("1/2 cup to ml", "1/2 cup to ml = 118.29411825 mL"),
        ("3 livres to onces", "3 livres to onces = 48 oz"),
        ("20 °C to °F", "20 °C to °F = 68 °F"),
        ("1.250.000 / 8", "1.250.000 / 8 = 156250"),
        ("23:40 to 7:15", "23:40 to 7:15 = 7 h 35 min"),
        ("(21:00/05:30) * 4", "(21:00/05:30) * 4 = 34 h"),
        ("from 22:00 to 6:00", "from 22:00 to 6:00 = 8 h"),
        ("1.5 GB to MB", "1.5 GB to MB = 1500 MB"),
        ("21:50 + 2:35", "21:50 + 2:35 = 00:25 the next day"),
        ("8:00 + 1:30 +0:45", "8:00 + 1:30 +0:45 = 10:15"),
        ("7:15 - 8 h", "7:15 - 8 h = 23:15 the day before"),
        ("8:00 + 3 days", "8:00 + 3 days = 08:00 3 days later"),
        ("8:00 - 2 days", "8:00 - 2 days = 08:00 2 days before"),
        ("1.5 million * 2", "1.5 million * 2 = 3000000"),
        ("square root of 16", "square root of 16 = 4"),
        ("log(1000)", "log(1000) = 3"),
        ("50 €/h * 35 h", "50 €/h * 35 h = 1750 EUR"),
        ("4.7 Go to Mo", "4.7 Go to Mo = 4700 MB"),
        ("22:15 + 9 h", "22:15 + 9 h = 07:15 the next day"),
    ] {
        assert_eq!(calculate(expression).ok().as_deref(), Some(result));
    }
}

/// The model writes `1.035` for a rate, but `3.500` only when it copies the
/// user's thousands.
#[test]
fn a_number_copied_from_the_user_is_asked_again() {
    for (expression, result) in [
        ("1.035 * 850", "1.035 * 850 = 879.75"),
        ("0.250 * 2", "0.250 * 2 = 0.5"),
        ("79.90 * 0.6", "79.90 * 0.6 = 47.94"),
    ] {
        assert_eq!(calculate(expression).ok().as_deref(), Some(result));
    }
    for expression in ["3.500 * 2", "2,500 * 2", "1,035 * 850", "10 * 12.250"] {
        let error = calculate(expression).expect_err(expression).to_string();
        assert!(error.contains("two ways"), "{expression}: {error}");
    }
}

#[test]
fn what_has_no_sure_result_says_why() {
    for (expression, why) in [
        ("1 / 0", "division by zero"),
        ("100 USD to EUR", "exchange rate"),
        ("sin(30)", "sin(30°)"),
        ("100 / 5 kg", "two ways"),
        (
            "7:15 - 23:40",
            "write 23:40/07:15 (= 7 h 35 min) or 07:15/23:40 (= 16 h 25 min)",
        ),
        ("8:40 * 2", "21:00 to 05:30"),
        ("5 kg to 3", "sign"),
        ("5 kg + 3", "kg and a number"),
        ("3 bananas", "bananas"),
        ("2026-12-25 - 2026-12-24", "dates"),
        ("9^9^9^9", "too large"),
        ("", "nothing"),
    ] {
        let error = calculate(expression).expect_err(expression).to_string();
        assert!(error.contains(why), "{expression}: {error}");
    }
}

/// `To`, a terabyte in French, once hid `to`.
#[test]
fn a_word_stands_for_one_thing() {
    for (at, (word, symbols)) in words::WORDS.iter().enumerate() {
        let twin = words::WORDS.iter().skip(at + 1).find(|(other, _)| {
            let letter = word.chars().count() == 1;
            other == word || !letter && other.to_lowercase() == word.to_lowercase()
        });
        assert_eq!(twin, None, "{word} is {symbols}");
    }
}
