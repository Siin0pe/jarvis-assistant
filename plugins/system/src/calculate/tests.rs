use super::*;

#[test]
fn percentages_units_and_divisions_are_exact() {
    for (expression, result) in [
        ("17% of 2349", "399.33"),
        ("17.5% of 2349.90", "411.2325"),
        ("2349 - 35% of 2349", "1526.85"),
        ("50 / 200 to %", "25%"),
        ("1250 / 7", "approx. 178.5714285714"),
        ("12 × 3 ÷ 4 − 1", "8"),
        ("0.1 + 0.2", "0.3"),
        ("1e-5 * 3", "0.00003"),
        ("15000 * 1.03^10", "approx. 20158.7456901618"),
        ("5'11\" to cm", "180.34 cm"),
        ("26 miles to km", "41.842944 km"),
        ("1/2 cup to ml", "118.29411825 ml"),
        ("10 km/h to m/s", "approx. 2.7777777778 m / s"),
        ("437 km / (5 hours) to km/h", "87.4 km / h"),
        ("12 kg / (3 kg)", "4"),
        ("10 km / 4 to m", "2500 m"),
        ("10 km / 4 in m", "2500 m"),
        ("(1 + 2) / 1e2", "0.03"),
        ("sin(0.5 * pi)", "1"),
        ("sin(30 degrés)", "0.5"),
        ("2 semaines to jours", "14 days"),
        ("2 heures to secondes", "7200 seconds"),
        ("3 livres to onces", "48 ounces"),
        ("90 km/h to m/s", "25 m / s"),
        ("20 °C to °F", "68 °F"),
        ("98 °F to °C", "approx. 36.6666666667 °C"),
        ("sin(30°)", "0.5"),
    ] {
        assert_eq!(
            calculate(expression).ok(),
            Some(format!("{expression} = {result}"))
        );
    }
}

#[test]
fn a_quantity_is_divided_by_a_whole_quantity() {
    for (expression, result) in [
        (
            "437 km / 5 hours to km/h",
            "437 km / (5 hours) to km/h = 87.4 km / h",
        ),
        (
            "437 km / 5 heures to km/h",
            "437 km / (5 heures) to km/h = 87.4 km / h",
        ),
        (
            "437 km per 5 hours",
            "437 km per (5 hours) = 87.4 km / hour",
        ),
        (
            "30 km / 1 hour 30 minutes to km/h",
            "30 km / (1 hour 30 minutes) to km/h = 20 km / h",
        ),
        (
            "100 km / 50 km/h to hours",
            "100 km / (50 km/h) to hours = 2 hours",
        ),
        ("12 kg ÷ 3kg", "12 kg ÷ (3kg) = 4"),
        ("100 m^2 / 5 m^2", "100 m^2 / (5 m^2) = 20"),
        (
            "9 m / 3 inches to 2 dp",
            "9 m / (3 inches) = approx. 118.1102362205",
        ),
        ("100 J / 4 °C", "100 J / (4 °C) = 25 J / °C"),
        ("6 m / 2 s^-1", "6 m / (2 s^-1) = 3 m s"),
        ("6 m^12 / 2 m^10", "6 m^12 / (2 m^10) = 3 m^2"),
    ] {
        assert_eq!(calculate(expression).ok().as_deref(), Some(result));
    }
}

/// `fend-core` answers 11, 148, 1, 0.13 and 61.569090910 to these.
#[test]
fn a_result_is_rounded_half_up() {
    for (expression, result) in [
        ("10.008 to 2 dp", "10.008 = 10.008"),
        ("882.03 / 6 to 2 dp", "882.03 / 6 = 147.005"),
        ("52 / 9224 to 2 dp", "52 / 9224 = approx. 0.005637467476"),
        ("10.008 to 4 significant figures", "10.008 = 10.008"),
        (
            "0.12 + 1/13000000000",
            "0.12 + 1/13000000000 = approx. 0.1200000001",
        ),
        ("677.26 / 11", "677.26 / 11 = approx. 61.5690909091"),
        (
            "1.00000000005 * 1",
            "1.00000000005 * 1 = approx. 1.0000000001",
        ),
        ("-2 / 3", "-2 / 3 = approx. -0.6666666667"),
        ("1 / 10^12", "1 / 10^12 = 0.000000000001"),
        ("sin(180°)", "sin(180°) = 0"),
        ("1/3 + 1/4 to fraction", "1/3 + 1/4 to fraction = 7/12"),
    ] {
        assert_eq!(calculate(expression).ok().as_deref(), Some(result));
    }
}

#[test]
fn thousands_set_apart_are_one_number() {
    for (expression, result) in [
        ("1.250.000 / 8", "1250000 / 8 = 156250"),
        ("1 250 000 / 8", "1250000 / 8 = 156250"),
        ("1\u{202f}250.50 * 2", "1250.50 * 2 = 2501"),
        ("20% of 12.000.000", "20% of 12000000 = 2400000"),
        ("1.250.000 + 350.000", "1250000 + 350000 = 1600000"),
        ("1.250.000 * 1.03", "1250000 * 1.03 = 1287500"),
        ("0.0005 * 2", "0.0005 * 2 = 0.001"),
        ("1.035 * 850", "1.035 * 850 = 879.75"),
        ("0.250 * 2", "0.250 * 2 = 0.5"),
        ("3.142 + 2.125", "3.142 + 2.125 = 5.267"),
    ] {
        assert_eq!(calculate(expression).ok().as_deref(), Some(result));
    }
}

#[test]
fn a_french_conversion_is_a_conversion() {
    assert_eq!(
        calculate("2 heures en secondes").ok().as_deref(),
        Some("2 heures to secondes = 7200 seconds")
    );
}

#[test]
fn a_quantity_in_two_units_is_one_number() {
    for (expression, result) in [
        (
            "3 hours 45 minutes * 2",
            "(3 hours 45 minutes) * 2 = 7.5 hours",
        ),
        ("2 * 3h 45min", "2 * (3h 45min) = 7.5 h"),
        (
            "3 hours 45 minutes / 3",
            "(3 hours 45 minutes) / 3 = 1.25 hours",
        ),
        (
            "8 hours - 3 hours 45 minutes",
            "8 hours - (3 hours 45 minutes) = 4.25 hours",
        ),
        (
            "3 pieds 5 pouces to cm",
            "(3 pieds 5 pouces) to cm = 104.14 cm",
        ),
        ("5 lb 3 oz to oz", "(5 lb 3 oz) to oz = 83 oz"),
        ("100 mod 30 mod 7", "100 mod 30 mod 7 = 3"),
    ] {
        assert_eq!(calculate(expression).ok().as_deref(), Some(result));
    }
}

#[test]
fn a_number_that_may_have_thousands_is_named() {
    for (expression, advice) in [
        ("1.000 * 5", ["write 1000", "write 1"]),
        ("3.500 * 2", ["write 3500", "write 3.5"]),
        ("10 * 12.250", ["write 12250", "write 12.25"]),
        ("1.250.000 * 1.050", ["write 1050", "write 1.0500"]),
        ("1.250.000 * 1.035", ["write 1035", "write 1.0350"]),
    ] {
        let error = calculate(expression).expect_err(expression).to_string();
        assert!(
            advice.iter().all(|part| error.contains(part)),
            "{expression}: {error}"
        );
    }
    assert_eq!(
        calculate("1.250.000 * 1.0350").ok().as_deref(),
        Some("1250000 * 1.0350 = 1293750")
    );
}

/// Each rule of [`REFUSED`], in order, with writings `fend-core` answers
/// wrong, or never.
#[test]
fn what_would_be_misread_is_refused() {
    let nested = "2(".repeat(9);
    let misread: [&[&str]; REFUSED.len()] = [
        &[&nested, &"1".repeat(121), &"1+\n".repeat(41)],
        &["2349,90 * 2", "1 25 / 7", "1.25.3 / 7", "1.250.00 / 7"],
        &["2026-12-25 - 2026-12-24"],
        &["2349 + 20%", "17 % * 2349"],
        &["100 / 10% of 355", "100 ÷ 10 % of 355"],
        &[
            "20 degrés C to F",
            "20 degrees C to F",
            "20 degrees Celsius to Fahrenheit",
        ],
        &[
            "sin 30",
            "2 * cos(60)",
            "sin(60 / 2)",
            "arcsin(0.5) * 180 / pi",
        ],
        &["twenty five * 2", "fifty-two", "two hundred five"],
        &[
            r"(\x.x x)(\x.x x)",
            "x: x",
            "x = 5",
            "1; 2",
            "@noapprox pi",
            "5€ * 3",
            "4!!",
        ],
    ];
    for (writings, (_, advice)) in misread.iter().zip(REFUSED) {
        for writing in *writings {
            let error = calculate(writing).expect_err(writing).to_string();
            assert!(error.contains(advice), "{writing}: {error}");
        }
    }
}

/// The longest and deepest calculations allowed neither hang nor fill the
/// stack.
#[test]
fn every_calculation_allowed_ends_in_time() {
    let nested = ["2(", "1+(", "-(", "sin("].map(|open| open.repeat(8) + "1" + &")".repeat(8));
    let repeated =
        ["-", "2^", "ln ", "2 kg ", "1/"].map(|part| part.repeat(119 / part.len()) + "1");
    let huge = ["9^9^9", "10^1000000", "10^300"].map(str::to_owned);
    for expression in nested.into_iter().chain(repeated).chain(huge) {
        let started = Instant::now();
        let _ended = calculate(&expression);
        assert!(started.elapsed() < TIME_MAX * 3, "{expression}");
    }
}

#[test]
fn what_has_no_result_is_an_error() {
    for expression in [
        "1 / 0",
        "100 USD to EUR",
        "3 kg to km",
        "bonjour",
        "12 +",
        "",
        "10^300",
    ] {
        assert!(calculate(expression).is_err(), "{expression}");
    }
}
