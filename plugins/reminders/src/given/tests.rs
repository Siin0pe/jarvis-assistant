//! The call as a whole: the day, and the words the plugin writes itself.

use jarvis_protocol::SaidTurn;
use serde_json::{Map, Value, json};

use super::{DAY_NOT_SAID, NOTHING_SAID, check};
use crate::names::RemindersTool;

fn object(arguments: Value) -> Map<String, Value> {
    let Value::Object(arguments) = arguments else {
        unreachable!("an object");
    };
    arguments
}

fn turn(said: &str) -> SaidTurn {
    SaidTurn {
        said: said.to_owned(),
        ..SaidTurn::default()
    }
}

/// The turn that answers `question`.
fn answer(said: &str, question: &str) -> SaidTurn {
    SaidTurn {
        before: question.to_owned(),
        questions: vec![question.to_owned()],
        ..turn(said)
    }
}

/// Whether a creation with `day` is refused as a day nobody said.
fn made_up(day: &str, turns: &[SaidTurn]) -> bool {
    let mut arguments = object(json!({ "daySaid": day }));
    check(RemindersTool::Create, &mut arguments, turns).is_err_and(|told| told == DAY_NOT_SAID)
}

#[test]
fn a_day_the_user_never_said_is_made_up() {
    for (request, day) in [
        ("Rappelle-moi à quinze heures d'appeler Alex", "demain"),
        ("Rappelle-moi à 15 h de sortir le chien", "le lendemain"),
        ("Remind me at 3 pm to call Alex", "tomorrow"),
        ("Rappelle-moi après-demain à 9 h", "demain"),
        ("Rappelle-moi Après demain à 9 h", "demain"),
        ("Rappelle-moi apres-demain à 9 h", "demain"),
        ("Rappelle-moi aprés-demain à 9 h", "demain"),
        ("Le surlendemain à 9 h", "demain"),
        ("Remind me the day after tomorrow at 9", "tomorrow"),
        ("Rappelle-moi demain à 9 h", "après-demain"),
        ("Rappelle-moi à 9 h", "surlendemain"),
    ] {
        assert!(made_up(day, &[turn(request)]), "{request}: {day}");
    }
}

#[test]
fn the_users_own_words_and_any_other_day_pass() {
    for (request, day) in [
        ("Rappelle-moi Demain à 9 h d'appeler Alex", "demain"),
        ("Remind me tomorrow at 9 to call Alex", "demain"),
        ("Le lendemain à 9 h", "demain"),
        ("Rappelle-moi le quinze à midi", "le 15"),
        ("Chaque lundi à 20 h, les poubelles", "tous les lundis"),
        ("Ce soir à 18 h, le pain", "aujourd'hui"),
        ("Rappelle-moi à 18 h", ""),
        ("Rappelle-moi après-demain à 9 h", "après-demain"),
        ("Le surlendemain à 9 h", "après-demain"),
        ("Rappelle-moi aprés-demain à 9 h", "après-demain"),
        ("Remind me the day after tomorrow at 9", "après-demain"),
        ("Rappelle-moi après tomorrow à 9 h", "après-demain"),
        ("Rappelle-moi demain et après-demain à 9 h", "demain"),
        ("Appelle Alex après, demain à 9 h", "demain"),
        ("Appelle Alex après… demain à 9 h", "demain"),
        ("Appelle Alex après\ndemain à 9 h", "demain"),
    ] {
        assert!(!made_up(day, &[turn(request)]), "{request}: {day}");
    }
}

#[test]
fn an_earlier_requests_day_is_its_own() {
    assert!(made_up(
        "demain",
        &[
            turn("Rappelle-moi à quinze heures de sortir le chien"),
            turn("Rappelle-moi demain à 18 h d'appeler le garage"),
        ]
    ));
}

#[test]
fn the_day_of_a_question_and_of_what_it_answers_counts() {
    assert!(!made_up(
        "demain",
        &[
            answer("Oui", "Demain à 9 heures ?"),
            turn("Rappelle-moi à 9 h d'appeler Alex"),
        ]
    ));
    assert!(!made_up(
        "demain",
        &[
            answer("À 9 h", "À quelle heure ?"),
            answer("D'appeler Alex", "De quoi ?"),
            turn("Rappelle-moi demain"),
        ]
    ));
}

#[test]
fn a_day_refused_on_a_change_is_not_told_to_move_the_reminder() {
    let mut arguments = object(json!({ "id": "r1", "daySaid": "demain" }));
    let told = check(
        RemindersTool::Update,
        &mut arguments,
        &[turn("Décale-le à 19 heures.")],
    );
    assert_eq!(told.unwrap_err(), DAY_NOT_SAID);
    assert!(DAY_NOT_SAID.contains("keeps its day"));
}

#[test]
fn time_added_is_written_from_the_users_words_and_drops_the_models_date() {
    let turns = [turn("rajoute 5 minutes")];
    let mut arguments = object(json!({ "id": "r1", "at": "2026-12-26T03:02" }));
    check(RemindersTool::Update, &mut arguments, &turns).expect("runs");
    assert_eq!(
        arguments,
        object(json!({ "id": "r1", "timeSaid": "rajoute 5 minutes" }))
    );
}

#[test]
fn a_whole_new_length_is_written_from_the_users_words() {
    let turns = [turn("en fait 20 minutes")];
    let mut arguments = object(json!({ "id": "r1", "at": "2026-12-26T03:02" }));
    check(RemindersTool::Update, &mut arguments, &turns).expect("runs");
    assert_eq!(
        arguments,
        object(json!({ "id": "r1", "at": "2026-12-26T03:02", "timeSaid": "20 minutes" }))
    );
}

/// What `daySaid` is, the call of `tool` checked against `request`.
fn day_kept(tool: RemindersTool, request: &str, written: &str) -> Value {
    let mut arguments = object(json!({ "daySaid": written }));
    check(tool, &mut arguments, &[turn(request)]).expect("runs");
    arguments["daySaid"].clone()
}

#[test]
fn the_day_after_another_is_not_written_as_tomorrow() {
    for (request, written, expected) in [
        (
            "J'ai une fête le 3 janvier, rappelle-moi le lendemain à 9 h",
            "demain",
            "le lendemain",
        ),
        (
            "J'ai une fête demain, rappelle-moi le lendemain",
            "demain",
            "le lendemain",
        ),
        (
            "Et le surlendemain à 9 h",
            "après-demain",
            "le surlendemain",
        ),
        ("Rappelle-moi Demain à 9 h", "demain", "demain"),
        ("Remind me tomorrow at 9", "demain", "demain"),
        (
            "Rappelle-moi après-demain à 9 h",
            "après-demain",
            "après-demain",
        ),
        ("Le lendemain à 9 h", "le lendemain", "le lendemain"),
        ("Rappelle-moi à 9 h", "", ""),
        // A weekday still corrects the model's date.
        ("Lundi à 9 h, la valise pour le lendemain", "lundi", "lundi"),
    ] {
        for tool in [RemindersTool::Create, RemindersTool::Update] {
            assert_eq!(day_kept(tool, request, written), expected, "{request}");
        }
    }
}

#[test]
fn a_reminder_put_off_by_days_is_not_counted_from_today() {
    for (request, written, expected) in [
        (
            "Repousse le dentiste de deux jours",
            "dans deux jours",
            "deux jours",
        ),
        (
            "Push the meeting in Paris back by a week",
            "in a week",
            "a week",
        ),
        (
            "Mets-le dans dix minutes",
            "dans dix minutes",
            "dans dix minutes",
        ),
    ] {
        assert_eq!(
            day_kept(RemindersTool::Update, request, written),
            expected,
            "{request}"
        );
    }
    // A new reminder has no other day to count from.
    for (request, written) in [
        ("Rappelle-moi d'ici trois jours", "dans trois jours"),
        ("Mets un minuteur de dix minutes", "dans dix minutes"),
    ] {
        assert_eq!(
            day_kept(RemindersTool::Create, request, written),
            written,
            "{request}"
        );
    }
}

/// The plugin does not count the days of a reminder that comes back.
#[test]
fn the_day_of_a_reminder_that_comes_back_stays() {
    let request = "Chaque mois je paie le 3, rappelle-moi la veille à 9 h";
    for (repeat, expected) in [("monthly", "le 3"), ("once", "la veille")] {
        let mut arguments = object(json!({ "daySaid": "le 3", "repeat": repeat }));
        check(RemindersTool::Create, &mut arguments, &[turn(request)]).expect("runs");
        assert_eq!(arguments["daySaid"], expected, "{repeat}");
    }
}

#[test]
fn words_with_nothing_to_check_them_against_are_refused() {
    for arguments in [json!({ "daySaid": "" }), json!({ "timeSaid": "5 minutes" })] {
        let told = check(RemindersTool::Create, &mut object(arguments), &[]);
        assert_eq!(told.unwrap_err(), NOTHING_SAID);
    }
    // The window's calls hold neither field.
    let mut window = object(json!({ "text": "x", "at": "2026-12-26T03:02" }));
    check(RemindersTool::Create, &mut window, &[]).expect("runs");
}
