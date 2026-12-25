//! The delays read, and what is no delay.

use jiff::SignedDuration;

use super::{Delay, adds_or_removes, is_the_clock_of, names_a_timer, read};

fn of(seconds: i64) -> Delay {
    Delay::Of(SignedDuration::from_secs(seconds))
}

#[test]
fn a_delay_is_read_in_french_and_in_english() {
    for (said, expected) in [
        ("dans dix minutes", 600),
        ("dix minutes", 600),
        ("10 minutes à partir de maintenant", 600),
        ("de 10min", 600),
        ("un minuteur de dix minutes", 600),
        ("d'ici vingt et une minutes", 21 * 60),
        ("90 secondes", 90),
        ("quatre-vingt-dix secondes", 90),
        ("deux minutes trente", 150),
        ("une minute et demie", 90),
        ("dans une heure", 3_600),
        ("dans une heure et demie", 5_400),
        ("dans une heure et quart", 4_500),
        ("dans 1h30", 5_400),
        ("dans deux heures et dix minutes", 7_800),
        ("dans 30 heures", 108_000),
        ("une demi-heure", 1_800),
        ("dans un quart d'heure", 900),
        ("trois quarts d'heure", 2_700),
        ("in ten minutes", 600),
        ("ten minutes from now", 600),
        ("in an hour and a half", 5_400),
        ("in one and a half hours", 5_400),
        ("half an hour", 1_800),
        ("in a quarter of an hour", 900),
        ("a 5-minute timer", 300),
        ("a timer for ten minutes", 600),
        ("compte à rebours de dix minutes", 600),
        ("un minuteur d'une heure", 3_600),
        ("mets un minuteur de dix minutes s'il te plaît", 600),
        ("sur dix minutes", 600),
        ("encore dix minutes", 600),
        ("à dix minutes", 600),
        ("5 m", 300),
        ("un minuteur de neuf minutes", 540),
        ("vingt-neuf minutes", 1_740),
        ("dix minutes tout de suite", 600),
        ("dix minutes pour les pâtes", 600),
        ("de deux heures", 7_200),
    ] {
        assert_eq!(read(said, true), Some(of(expected)), "{said}");
    }
}

#[test]
fn an_hour_alone_may_be_one_of_the_clock() {
    for (said, seconds) in [
        ("une heure", 3_600),
        ("pour deux heures", 7_200),
        ("1h30", 5_400),
        ("18 h 30", 66_600),
    ] {
        let delay = SignedDuration::from_secs(seconds);
        let or_clock = Delay::OrClock {
            length: delay,
            purpose: said.starts_with("pour"),
        };
        assert_eq!(read(said, true), Some(or_clock), "{said}");
        assert_eq!(read(said, false), Some(or_clock), "{said}");
    }
    let at = |hour, minute| jiff::civil::date(2026, 12, 24).at(hour, minute, 0, 0);
    let hours = SignedDuration::from_hours;
    let now = at(16, 12);
    assert!(is_the_clock_of(hours(18), true, at(18, 0), now));
    assert!(is_the_clock_of(hours(6), true, at(18, 0), now));
    assert!(!is_the_clock_of(hours(6), true, at(18, 30), now));
    assert!(!is_the_clock_of(hours(30), true, at(6, 0), now));
    assert!(is_the_clock_of(hours(18), false, at(18, 0), now));
    assert!(!is_the_clock_of(hours(6), false, at(18, 0), now));
    let tomorrow = at(2, 0).tomorrow().unwrap();
    assert!(!is_the_clock_of(hours(2), true, tomorrow, now));
}

#[test]
fn a_number_alone_has_no_unit() {
    for said in [
        "dans dix",
        "in 10",
        "un minuteur de dix",
        "pendant dix",
        "dix",
    ] {
        assert_eq!(read(said, false), Some(Delay::NoUnit), "{said}");
    }
    // « Rappelle-moi pour dix » may be ten o'clock.
    for said in ["pour dix", "à dix"] {
        assert_eq!(read(said, false), None, "{said}");
        assert_eq!(read(said, true), Some(Delay::NoUnit), "{said}");
    }
}

#[test]
fn anything_else_is_no_delay() {
    for said in [
        "",
        "à dix heures",
        "à 9 h",
        "midi",
        "une heure avant",
        "dix minutes avant midi",
        "dix minutes à 18 h",
        "dix minutes dans une heure",
        "à 18 h un minuteur de dix minutes",
        "dans une heure, un minuteur de dix minutes",
        "at 6 pm, a timer for ten minutes",
        "dans trois jours",
        "dans 1,5 heure",
        "dans zéro minute",
        "dans dix dix minutes",
        "dans 99999 minutes",
        "demain dans une heure",
    ] {
        for timer in [false, true] {
            assert_eq!(read(said, timer), None, "{said}, {timer}");
        }
    }
}

#[test]
fn a_timer_is_named_first() {
    assert!(names_a_timer("minuteur"));
    assert!(names_a_timer("un minuteur de dix minutes"));
    assert!(names_a_timer("timer for the pasta"));
    assert!(names_a_timer("ten minute timer"));
    assert!(names_a_timer("petit minuteur"));
    assert!(names_a_timer("compte à rebours"));
    assert!(!names_a_timer("acheter un minuteur"));
    assert!(!names_a_timer("les pâtes"));
}

#[test]
fn a_delay_ends_that_long_after_now_to_the_second() {
    // 24 December 2026, 16:12:27.4 in Paris.
    let now = jiff::civil::date(2026, 12, 24)
        .at(16, 12, 27, 400_000_000)
        .in_tz("Europe/Paris")
        .unwrap();
    let at = super::after(&now, SignedDuration::from_mins(10)).unwrap();
    assert_eq!(at.datetime().to_string(), "2026-12-24T16:22:27");
}

#[test]
fn later_on_is_no_time_added() {
    assert!(adds_or_removes("dix minutes de plus"));
    assert!(adds_or_removes("enlève cinq minutes"));
    assert!(!adds_or_removes("dix minutes plus tard"));
}
