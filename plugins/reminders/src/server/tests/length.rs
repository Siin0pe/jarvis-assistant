//! A length of time said in everyday words, read or refused.

use super::{afternoon, said};

/// « Une dizaine de minutes » rang twenty minutes later, the date of the
/// model: a length that nobody read was kept with it (JAR-526).
#[tokio::test]
async fn a_length_said_in_everyday_words_is_the_one_kept() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    for (day, time, rings) in [
        ("", "une dizaine de minutes", "13:17"),
        ("", "pour une dizaine de minutes", "13:17"),
        ("", "dans une bonne dizaine de minutes stp", "13:17"),
        (
            "dans une dizaine de minutes",
            "une dizaine de minutes",
            "13:17",
        ),
        ("", "dans 1,5 heure", "14:37"),
        ("", "2 petites minutes", "13:09"),
        ("", "dix minuttes", "13:17"),
        ("", "10 minutes s'il te plait merci", "13:17"),
        ("", "à peu près 10 minutes", "13:17"),
        ("", "au bout de 10 minutes", "13:17"),
        ("", "10 mns", "13:17"),
        // Typed in the application, as is.
        ("", "une dizaine de minute stp", "13:17"),
        ("", "mais un minuteur de une dizaine de minute stp", "13:17"),
        ("", "dans dix minutes jarvis", "13:17"),
        ("aujourd'hui dans dix minutes", "dans dix minutes", "13:17"),
        ("tout de suite stp", "dix minutes", "13:17"),
        ("là maintenant", "dix minutes", "13:17"),
        ("un minuteur", "dix minutes", "13:17"),
        ("ce soir", "dans dix minutes", "13:17"),
        ("aujourd'hui", "10 minuttes", "13:17"),
        ("2026-12-24", "10 minutes", "13:17"),
        ("", "10 minutes dans le four", "13:17"),
        ("", "10 minutes pour le gâteau de dimanche", "13:17"),
        ("dans 10 minutes", "", "13:17"),
        ("dans 10 minutes", "10", "13:17"),
        ("", "aujourd'hui dans 10 minuttes", "13:17"),
        ("", "quarente cinq minutes", "13:52"),
        ("", "1½ heure", "14:37"),
    ] {
        for text in ["Minuteur", "les pâtes"] {
            let (refused, told) = said(&server, [day, time, text, MODELS_OWN]).await;
            assert!(!refused, "{time}: {told}");
            let first = format!("rings today, 2026-12-24 {rings}");
            assert!(told.contains(&first), "{time}, {text}: {told}");
        }
    }
}

/// The date the model worked out, twenty minutes away.
const MODELS_OWN: &str = "2026-12-24T13:27";

#[tokio::test]
async fn a_length_said_and_not_understood_never_takes_the_models_date() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    for (day, time) in [
        ("", "quelques minutes"),
        ("dans quelques minutes", "quelques minutes"),
        ("", "pour quelques minutes"),
        ("", "5 à 10 minutes"),
        ("", "dans cinq ou dix minutes"),
        ("", "dans une poignée de minutes"),
        ("", "dans 1.500 minutes"),
        ("", "dans quelques heures"),
        ("", "un minuteur dans quelques minutes"),
        ("", "in a few minutes"),
        ("", "dans quelques minutes avant de partir"),
        ("", "dans un instant"),
        ("", "dans 2h ou 3h"),
        ("", "dans moins de 2h"),
        ("", "entre 5 et 10 minutes"),
        ("aujourd'hui", "dans 5,10 minutes"),
        ("", "dans 10 minutes, non, dans 20 minutes"),
        ("", "dans 10 minutes ou dans 20 minutes"),
        ("", "d'ici moins de deux heures"),
        ("", "10 minutes de plus"),
        ("", "10 minutes puis 5 minutes"),
        ("", "à peine quelques minutes"),
        ("", "10 minutes bidule"),
    ] {
        for text in ["Minuteur", "les pâtes"] {
            let (refused, told) = said(&server, [day, time, text, MODELS_OWN]).await;
            assert!(refused, "{day}, {time}, {text}: {told}");
            assert!(told.contains("not a single clear one"), "{told}");
            assert!(told.contains("never say that the unit is missing"));
        }
    }
    for time in [
        "quelques minutes à 18 h",
        "à 18 h un minuteur de quelques minutes",
        "2 à 3 heures",
        "10 minutes, 12 œufs dans l'eau",
        "quelques heures à partir de 18 h",
        "1:30",
        "à peine quelques minutes",
        "à peine 10 bidules minutes",
        "10 minutes par jour",
    ] {
        let (refused, told) = said(&server, ["", time, "Minuteur", MODELS_OWN]).await;
        assert!(
            refused && told.contains("not a single clear one"),
            "{time}: {told}"
        );
    }
    let (refused, told) = said(&server, ["", "maintenant", "Minuteur", MODELS_OWN]).await;
    assert!(
        refused && told.contains("no length for the timer"),
        "{told}"
    );
    assert!(!dir.path().join("reminders.json").exists());
}

/// Words that hold a unit or its letter, and give an hour or a moment.
#[tokio::test]
async fn an_hour_is_not_taken_for_a_length_that_cannot_be_read() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    for (time, at) in [
        ("ce soir s'il te plaît", "2026-12-24T20:00"),
        ("quelques minutes avant midi", "2026-12-25T11:55"),
        ("une heure avant mon rendez-vous", "2026-12-24T15:00"),
        ("vers dix heures moins dix", "2026-12-24T21:50"),
        ("15 heures 30 minutes", "2026-12-24T15:30"),
        ("18 heures 5 minutes ce soir", "2026-12-24T18:05"),
        ("huit heures moins cinq minutes", "2026-12-24T19:55"),
        ("dix minutes il faut partir à 18 h", "2026-12-24T18:00"),
        ("dans la journée, 15h", "2026-12-24T15:00"),
        ("d'ici 18h", "2026-12-24T18:00"),
        ("ten minutes to six", "2026-12-24T17:50"),
        ("5 minutes past 8", "2026-12-24T20:05"),
        ("dix minutes apres le repas", "2026-12-24T20:30"),
        ("10 minutes d'avance", "2026-12-24T14:50"),
    ] {
        let (refused, told) = said(&server, ["", time, "le garage", at]).await;
        assert!(!refused, "{time}: {told}");
        assert!(told.contains(&at.replace('T', " ")), "{time}: {told}");
    }
}

/// A timer said for a later day needs its hour: the one of the model is not
/// kept.
#[tokio::test]
async fn a_length_for_a_later_day_asks_for_the_hour() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    for day in ["demain", "ce soir", "lundi prochain"] {
        let (refused, told) = said(&server, [day, "dix minutes", "Minuteur", MODELS_OWN]).await;
        assert!(refused && told.contains("at what hour"), "{day}: {told}");
    }
}

/// « En fait mets plutôt une vingtaine de minutes » added a third timer, and
/// Jarvis said nothing of the two that still ran.
#[tokio::test]
async fn a_timer_added_beside_others_says_they_still_run() {
    let dir = tempfile::tempdir().expect("tempdir");
    let server = afternoon(&dir);
    let (_, told) = said(&server, ["", "à 18 h", "le garage", "2026-12-24T18:00"]).await;
    assert!(!told.contains("already running"), "{told}");
    let (_, told) = said(&server, ["", "30 minutes", "Minuteur", MODELS_OWN]).await;
    assert!(!told.contains("already running"), "{told}");
    let (_, told) = said(&server, ["", "10 minutes", "Minuteur pâtes", MODELS_OWN]).await;
    assert!(told.contains("1 already running"), "{told}");
    let (_, told) = said(&server, ["", "20 minutes", "Minuteur", MODELS_OWN]).await;
    assert!(told.contains("2 already running"), "{told}");
    let next = told.split("already running").nth(1).unwrap_or_default();
    assert!(next.contains("Minuteur pâtes"), "{told}");
    // A reminder in twenty minutes is no timer.
    let (_, told) = said(&server, ["", "dans 20 minutes", "le garage", MODELS_OWN]).await;
    assert!(!told.contains("already running"), "{told}");
}
