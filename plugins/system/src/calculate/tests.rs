use super::calculate;

#[test]
fn a_calculation_is_given_with_its_result() {
    for (expression, result) in [
        ("17.5% * 2349.90", "17.5% * 2349.90 = 411.2325"),
        ("2349 + 20%", "2349 + 20% = 2818.8"),
        ("1250 / 7", "1250 / 7 ≈ 178.5714285714"),
        ("882.03 / 6 → 0.01", "882.03 / 6 → 0.01 = 147.01"),
        ("437 km / 5 h", "437 km / 5 h = 87.4 km/h"),
        ("3 h 45 min * 2", "3 h 45 min * 2 = 7.5 h"),
        ("1/2 cup_us → mL", "1/2 cup_us → mL = 118.29411825 mL"),
        ("3 lb → oz", "3 lb → oz = 48 oz"),
        ("20 °C → °F", "20 °C → °F = 68 °F"),
        ("1.250.000 / 8", "1.250.000 / 8 = 156250"),
        ("23:40 → 7:15", "23:40 → 7:15 = 7 h 35 min"),
        ("(21:00/05:30) * 4", "(21:00/05:30) * 4 = 34 h"),
        ("22:00 → 6:00", "22:00 → 6:00 = 8 h"),
        ("1.5 GB → MB", "1.5 GB → MB = 1500 MB"),
        ("21:50 + 2:35", "21:50 + 2:35 = 00:25 the next day"),
        ("8:00 + 1:30 +0:45", "8:00 + 1:30 +0:45 = 10:15"),
        ("7:15 - 8 h", "7:15 - 8 h = 23:15 the day before"),
        ("8:00 + 3 d", "8:00 + 3 d = 08:00 3 days later"),
        ("8:00 - 2 d", "8:00 - 2 d = 08:00 2 days before"),
        ("1.5e6 * 2", "1.5e6 * 2 = 3000000"),
        ("sqrt(16)", "sqrt(16) = 4"),
        ("lg(1000)", "lg(1000) = 3"),
        ("50 EUR/h * 35 h", "50 EUR/h * 35 h = 1750 EUR"),
        ("4.7 GB → MB", "4.7 GB → MB = 4700 MB"),
        ("22:15 + 9 h", "22:15 + 9 h = 07:15 the next day"),
    ] {
        assert_eq!(calculate(expression).ok().as_deref(), Some(result));
    }
}

/// A point sets the decimals apart, a comma the thousands.
#[test]
fn a_number_is_read_with_a_decimal_point() {
    for (expression, result) in [
        ("1.035 * 850", "1.035 * 850 = 879.75"),
        ("3.500 * 2", "3.500 * 2 = 7"),
        ("2,500 * 2", "2,500 * 2 = 5000"),
    ] {
        assert_eq!(calculate(expression).ok().as_deref(), Some(result));
    }
}

#[test]
fn a_calculation_written_in_words_is_refused() {
    for (expression, word) in [
        ("17.5% of 2349.90", "of"),
        ("80 kg to pounds", "to"),
        ("square root of 16", "square"),
        ("3 fois 2", "fois"),
        ("2 heures + 30 min", "heures"),
        ("1.5 million * 2", "million"),
    ] {
        let error = calculate(expression).expect_err(expression).to_string();
        let why = format!("unknown word: {word}");
        assert!(error.contains(&why), "{expression}: {error}");
        assert!(error.contains("unit symbols"), "{expression}: {error}");
    }
}

#[test]
fn what_has_no_sure_result_says_why() {
    for (expression, why) in [
        ("1 / 0", "division by zero"),
        ("100 USD → EUR", "exchange rate"),
        ("sin(30)", "sin(30°)"),
        ("100 / 5 kg", "two ways"),
        (
            "7:15 - 23:40",
            "it reads in two ways: 23:40/07:15 (= 7 h 35 min) or 07:15/23:40 (= 16 h 25 min)",
        ),
        ("8:40 * 2", "21:00 → 05:30"),
        ("5 kg → 3", "sign"),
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

#[test]
fn a_refused_calculation_is_a_reason_and_its_detail() {
    let error = calculate("1 / 0").expect_err("no result").to_string();
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&error).expect("fields"),
        serde_json::json!({
            "reason": "not_calculated",
            "detail": "it has no result: a division by zero",
        })
    );
}
