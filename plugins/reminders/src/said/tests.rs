//! Rules on the day and time words the user actually said (`daySaid`,
//! `timeSaid`), in French and in English.

use super::{MissingWhen, SaidDay, SaidTime, SaidWhen};

fn day(text: &str) -> SaidDay {
    SaidDay(text.to_owned())
}

fn time(text: &str) -> SaidTime {
    SaidTime(text.to_owned())
}

#[test]
fn missing_errors_keep_the_exact_messages_the_model_reads() {
    assert_eq!(
        MissingWhen::Time.to_string(),
        "Not created: the user gave no time. Ask the user for it, and propose none."
    );
    assert_eq!(
        MissingWhen::Day.to_string(),
        "Not created: the user gave no day. Ask the user for it, and propose none."
    );
    assert_eq!(
        MissingWhen::DayAndTime.to_string(),
        "Not created: the user gave no day and no time. Ask the user for it, and propose none."
    );
}

#[test]
fn rule_one_refuses_empty_time_and_empty_day_when_required() {
    let empty_day = day("");
    let blank_day = day("   ");
    let given_day = day("demain");
    let empty_time = time("");
    let blank_time = time(" \t ");
    let given_time = time("à 9 heures");

    assert_eq!(
        SaidWhen::new(Some(&given_day), Some(&empty_time)).check(false),
        Err(MissingWhen::Time)
    );
    assert_eq!(
        SaidWhen::new(Some(&empty_day), Some(&blank_time)).check(false),
        Err(MissingWhen::Time)
    );
    assert_eq!(
        SaidWhen::new(Some(&empty_day), Some(&given_time)).check(false),
        Ok(()),
        "a one-time, daily, weekdays or weekly reminder needs no daySaid"
    );
    assert_eq!(
        SaidWhen::new(Some(&empty_day), Some(&given_time)).check(true),
        Err(MissingWhen::Day),
        "a monthly or yearly reminder needs a day"
    );
    assert_eq!(
        SaidWhen::new(Some(&blank_day), Some(&given_time)).check(true),
        Err(MissingWhen::Day)
    );
    assert_eq!(
        SaidWhen::new(Some(&empty_day), Some(&empty_time)).check(true),
        Err(MissingWhen::DayAndTime)
    );
}

#[test]
fn rule_two_refuses_day_only_time_said_in_french() {
    let no_day = day("");
    for phrase in [
        "demain",
        "Demain",
        "après-demain",
        "apres-demain",
        "aujourd'hui",
        "aujourd’hui",
        "dans trois jours",
        "dans deux jours",
        "dans 3 jours",
        "tous les jours",
        "lundi",
        "lundi prochain",
        "tous les lundis",
        "pour dimanche",
        "vendredi",
        "jeudi",
        "la semaine prochaine",
        "dans une semaine",
        "ce week-end",
        "ce weekend",
        "le mois prochain",
        "chaque mois",
        "le 5 janvier",
        "l'année prochaine",
        "dans un an",
        "demain matin",
    ] {
        let said_time = time(phrase);
        assert_eq!(
            SaidWhen::new(Some(&no_day), Some(&said_time)).check(false),
            Err(MissingWhen::Time),
            "{phrase:?} names only a day"
        );
    }

    let monthly_only = time("chaque mois");
    assert_eq!(
        SaidWhen::new(Some(&no_day), Some(&monthly_only)).check(true),
        Err(MissingWhen::DayAndTime)
    );
}

#[test]
fn rule_two_refuses_day_only_time_said_in_english() {
    let no_day = day("");
    for phrase in [
        "tomorrow",
        "Tomorrow",
        "today",
        "in three days",
        "in 2 days",
        "every day",
        "next monday",
        "every monday",
        "sunday",
        "next week",
        "this weekend",
        "every month",
        "January 5",
        "next year",
        "tomorrow morning",
    ] {
        let said_time = time(phrase);
        assert_eq!(
            SaidWhen::new(Some(&no_day), Some(&said_time)).check(false),
            Err(MissingWhen::Time),
            "{phrase:?} names only a day"
        );
    }
}

#[test]
fn accepted_time_phrases_pass_in_french_and_english() {
    let given_day = day("le premier de chaque mois");
    for phrase in [
        "à neuf heures",
        "à 9 heures",
        "dans une demi-heure",
        "dans un quart d'heure",
        "dans une heure",
        "dans dix minutes",
        "dans 30 secondes",
        "demain à 9 h",
        "demain à 9 heures",
        "demain midi",
        "à midi",
        "à minuit",
        "lundi à 14 h 30",
        "lundi à 14h30",
        "après-demain à 7 h 15",
        "ce soir à 22 heures",
        "in twenty minutes",
        "in an hour",
        "in half an hour",
        "in 15 min",
        "in 30 seconds",
        "tomorrow at 9 am",
        "tomorrow at 9 a.m.",
        "tomorrow at 5pm",
        "tomorrow at 3:30",
        "Monday at 8 o'clock",
        "at noon",
        "at midnight",
        // A bare hour after a preposition.
        "demain à 9",
        "lundi vers huit",
        "demain à neuf",
        "tomorrow at 9",
        "tomorrow at nine",
        "monday around 8",
        "friday at half past nine",
        // When in doubt (no day word), accept.
        "à huit",
        "vers 20",
        "ce soir",
    ] {
        let said_time = time(phrase);
        assert_eq!(
            SaidWhen::new(Some(&given_day), Some(&said_time)).check(true),
            Ok(()),
            "{phrase:?} must pass"
        );
    }
}

#[test]
fn absent_fields_pass_unchecked() {
    assert_eq!(SaidWhen::new(None, None).check(false), Ok(()));
    assert_eq!(SaidWhen::new(None, None).check(true), Ok(()));
}
