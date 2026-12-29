//! The length of a delay comes from the user, its number and its unit: a tool
//! that takes their own words for it (`timeSaid`) is not run with « vingt
//! minutes » for « une dizaine de minutes », nor with « heures » or « minutes »
//! they never said. Asked for « un minuteur de dix », the model wrote « dix
//! minutes » once and « dix heures » the next time (JAR-526).

use std::sync::LazyLock;

use jarvis_protocol::SaidTurn;
use serde_json::{Map, Value};

use super::request::{self, Part};
use crate::names::RemindersTool;
use crate::said_length::{self, Change, DAY_PARTS, FROM_NOW, TIMERS, Unit, lasts_as_long};

mod en;
mod fr;

/// The argument that holds the user's own words for the time or the delay.
pub(super) const TIME_SAID: &str = "timeSaid";

/// What the model reads for a unit the user did not say. It never repeats it.
const UNIT_NOT_SAID: &str = "Not run: the user never said the unit you wrote in timeSaid. Nothing \
     was created or changed. If they gave one, copy their words exactly and call the tool again now. If they \
     gave a number alone, ask them whether it is minutes or hours, and create nothing until they \
     answer.";

/// What the model reads for a number the user did not say. It never repeats it.
const NUMBER_NOT_SAID: &str = "Not run: the user never said the number you wrote in timeSaid. \
     Nothing was created or changed. Copy the user's own words for the length, exactly, without working them \
     out, and call the tool again now. If they gave no length, ask them how long, and propose \
     none.";

/// What follows a clock lead when it announces no hour.
static NO_HOUR: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| fr::NO_HOUR.iter().chain(en::NO_HOUR).copied().collect());

/// Hours of the clock with a name of their own.
static NAMED_HOURS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    fr::NAMED_HOURS
        .iter()
        .chain(en::NAMED_HOURS)
        .copied()
        .collect()
});

/// Words before an hour of the clock.
static CLOCK_LEADS: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    fr::CLOCK_LEADS
        .iter()
        .chain(en::CLOCK_LEADS)
        .copied()
        .collect()
});

/// Parts of an hour, which the model may write in minutes.
static PARTS: LazyLock<Vec<&'static str>> =
    LazyLock::new(|| fr::PARTS.iter().chain(en::PARTS).copied().collect());

/// The words `arguments` give for a delay, when they are one: they name a
/// unit, and are no hour of the clock.
fn delay<'a>(arguments: &'a Map<String, Value>, turns: &[SaidTurn]) -> Option<&'a str> {
    let said = arguments.get(TIME_SAID)?.as_str()?;
    let units = units(said);
    let clock = units.contains(&Unit::Hour) && is_clock(said, turns);
    (!units.is_empty() && !clock).then_some(said)
}

/// What the model reads when `arguments` give a delay of a unit or a length
/// the request does not say. The whole lengths are compared: « 30 minutes » is
/// no « 1h30 ».
pub(super) fn made_up(
    tool: RemindersTool,
    arguments: &Map<String, Value>,
    turns: &[SaidTurn],
) -> Option<&'static str> {
    let said = delay(arguments, turns)?;
    let units = units(said);
    // A longer unit may be written in a shorter one: « une heure et demie »
    // is 90 minutes.
    let gives_the_unit = |found: &[Unit]| {
        found
            .iter()
            .any(|unit| units.iter().any(|written| written <= unit))
    };
    if !request::says(
        turns,
        |text| {
            names(text, PARTS.as_slice())
                || lasts_as_long(text, said)
                || gives_the_unit(&self::units(text))
        },
        // « En minutes ou en heures ? » gives neither.
        |text| {
            let mut asked = self::units(text);
            asked.dedup();
            asked.len() == 1 && gives_the_unit(&asked)
        },
    ) {
        return Some(UNIT_NOT_SAID);
    }
    // « Passe-le de dix à vingt minutes » gives the old length too, which is no
    // answer.
    let changes = tool == RemindersTool::Update;
    let gives = |text: &str| {
        changes
            .then(|| said_length::is_the_new_length(text, said))
            .flatten()
            .unwrap_or_else(|| said_length::gives(text, said))
    };
    (!request::says(turns, gives, gives)).then_some(NUMBER_NOT_SAID)
}

/// Whether `call` gives, as the whole new length of a timer, the one the
/// request adds or takes off: « rajoute cinq minutes » became « 5 minutes »,
/// and a timer of twenty minutes rang fifteen minutes too early.
pub(super) fn added(
    tool: RemindersTool,
    arguments: &Map<String, Value>,
    turns: &[SaidTurn],
) -> bool {
    let Some(said) = arguments.get(TIME_SAID).and_then(Value::as_str) else {
        return false;
    };
    // « Rajoute cinq minutes » is what the plugin wants.
    if tool != RemindersTool::Update || said_length::shift(said).is_some() {
        return false;
    }
    // « Une heure » may be one of the clock: the request says it is added.
    if delay(arguments, turns).is_none() {
        let tied = |text: &str| said_length::is_tied(text, said);
        let answers = |text: &str| asks_how_much(text) || tied(text);
        if !request::says(turns, tied, answers) {
            return false;
        }
    }
    let parts = request::parts(turns);
    // « Prolonge-le », « De combien ? », « cinq minutes ».
    let mut length = false;
    for (at, part) in parts.iter().enumerate() {
        let (change, asked) = match part {
            Part::Said(text) | Part::Asked(text) if asks_for_a_whole(text) => return false,
            Part::Said(text) => (said_length::change(text), false),
            Part::Asked(text) => (said_length::change(text), true),
        };
        match change {
            Change::Added => return true,
            Change::AddedUnsaid if length => return true,
            Change::Length => length = true,
            // « De combien ? », « mets cinq minutes »
            Change::Whole if !asked => match (part, parts.get(at + 1)) {
                // « Lequel ? », « le minuteur à vingt minutes »
                (Part::Said(text), Some(Part::Asked(question)))
                    if request::asks_which(question) && !said_length::lasts_as_long(text, said) => {
                }
                (Part::Said(text), Some(Part::Asked(question)))
                    if asks_how_much(question) && !reaches(text) =>
                {
                    length = true;
                }
                _ => return false,
            },
            // « Celui qui sonne dans huit minutes ? » sets nothing.
            Change::Whole | Change::AddedUnsaid | Change::Nothing => {}
        }
    }
    false
}

/// Whether `question` asks for the whole new length, whatever the user first
/// asked: « Raccourcis le minuteur », « À combien de minutes ? ». An answer
/// may say it too: « vingt minutes en tout ».
pub(super) fn asks_for_a_whole(question: &str) -> bool {
    let question = question.to_lowercase().replace('\u{2019}', "'");
    fr::asks_for_a_whole(&question) || en::asks_for_a_whole(&question)
}

/// Whether `question` asks how much to add or take off, or proposes it: « De
/// combien ? », « De cinq minutes ? ».
pub(super) fn asks_how_much(question: &str) -> bool {
    let question = question.to_lowercase();
    fr::asks_how_much(&question) || en::asks_how_much(&question)
}

/// Whether `answer` gives where the length ends up: « mets-le à dix minutes ».
pub(super) fn reaches(answer: &str) -> bool {
    answer
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| fr::reaches(word) || en::reaches(word))
}

/// Whether the hours of `said` are of the clock: no word makes them a delay,
/// and they or the request follow « à », or the request gives no delay.
fn is_clock(said: &str, turns: &[SaidTurn]) -> bool {
    let delay = |text: &str| names(text, &TIMERS) || follows(text, &FROM_NOW, &DAY_PARTS);
    !follows(said, &FROM_NOW, &DAY_PARTS)
        && (gives_an_hour(said)
            || request::says(turns, gives_an_hour, gives_an_hour)
            || !(delay(said) || request::says(turns, delay, delay)))
}

/// Whether `text` announces an hour of the clock: « à neuf », « midi ».
fn gives_an_hour(text: &str) -> bool {
    follows(text, CLOCK_LEADS.as_slice(), NO_HOUR.as_slice()) || names(text, NAMED_HOURS.as_slice())
}

/// Whether a word of `text` other than one of `but` comes just after one of
/// `leads`.
fn follows(text: &str, leads: &[&str], but: &[&str]) -> bool {
    let text = text.to_lowercase();
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    words
        .windows(2)
        .any(|pair| leads.contains(&pair[0]) && !but.contains(&pair[1]))
}

/// Whether `text` holds one of `wanted`.
fn names(text: &str, wanted: &[&str]) -> bool {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| wanted.contains(&word))
}

/// The units `text` names: whole words, or written against a number
/// (« 1h30 », « 10min », « 18:30 »). A letter alone needs its number: « s'il
/// te plaît » says no second.
fn units(text: &str) -> Vec<Unit> {
    let text = text
        .to_lowercase()
        .replace('\u{2019}', "'")
        .replace("s'il", "");
    let mut units = Vec::new();
    let mut after_number = false;
    if text
        .as_bytes()
        .windows(3)
        .any(|three| three[0].is_ascii_digit() && three[1] == b':' && three[2].is_ascii_digit())
    {
        units.push(Unit::Hour);
    }
    for word in text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
    {
        let name = word.trim_start_matches(|c: char| c.is_ascii_digit());
        let counted = after_number || name.len() < word.len();
        let letters = name
            .split(|c: char| c.is_ascii_digit())
            .next()
            .unwrap_or_default();
        if counted || letters.len() > 1 {
            units.extend(Unit::of(letters));
        }
        after_number = name.is_empty();
    }
    units
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::SaidTurn;
    use serde_json::{Map, Value, json};

    use super::added;
    use crate::names::RemindersTool;

    /// A call of the model: its tool and arguments.
    struct Call(RemindersTool, Map<String, Value>);

    fn call(tool: RemindersTool, arguments: Value) -> Call {
        let Value::Object(arguments) = arguments else {
            unreachable!("an object");
        };
        Call(tool, arguments)
    }

    fn create(time_said: &str) -> Call {
        call(
            RemindersTool::Create,
            json!({ "timeSaid": time_said, "text": "Minuteur" }),
        )
    }

    fn update(time_said: &str) -> Call {
        call(
            RemindersTool::Update,
            json!({ "timeSaid": time_said, "text": "Minuteur" }),
        )
    }

    fn made_up(call: &Call, turns: &[SaidTurn]) -> bool {
        super::made_up(call.0, &call.1, turns).is_some()
    }

    fn user(text: &str) -> Vec<SaidTurn> {
        dialogue(&[text])
    }

    /// The turns of `texts`, the user's and Jarvis's one after the other.
    fn dialogue(texts: &[&str]) -> Vec<SaidTurn> {
        let mut turns: Vec<SaidTurn> = (0..texts.len())
            .step_by(2)
            .map(|at| {
                let before = at.checked_sub(1).map_or("", |before| texts[before]);
                SaidTurn {
                    said: texts[at].to_owned(),
                    before: before.to_owned(),
                    questions: before
                        .contains('?')
                        .then(|| before.to_owned())
                        .into_iter()
                        .collect(),
                    done: false,
                }
            })
            .collect();
        turns.reverse();
        turns
    }

    fn is_added(call: &Call, texts: &[&str]) -> bool {
        added(call.0, &call.1, &dialogue(texts))
    }

    #[test]
    fn a_unit_the_user_never_said_is_made_up() {
        for (request, said, text) in [
            ("Mets un minuteur de dix", "dans dix minutes", "Minuteur"),
            ("Mets un minuteur, pendant dix", "dix heures", "Minuteur"),
            (
                "Un minuteur de dix s'il te plaît",
                "dix secondes",
                "Minuteur",
            ),
            ("Un minuteur de dix minutes", "dix heures", "Minuteur"),
            (
                "Rappelle-moi le four dans dix",
                "dans dix heures",
                "le four",
            ),
            ("Set a timer for ten", "ten minutes", "Timer"),
            ("Les fours dans dix", "dans dix heures", "les fours"),
            (
                "Un minuteur de dix pour les pâtes",
                "dix heures",
                "les pâtes",
            ),
            ("Le four dans dix", "dans dix heures", "le four"),
            ("Rappelle-moi le four dans dix", "dix heures", "le four"),
            ("Un minuteur de 10 s'il te plaît", "10 secondes", "Minuteur"),
            (
                "Un minuteur de dix à partir de maintenant",
                "dix heures",
                "Minuteur",
            ),
        ] {
            let call = call(
                RemindersTool::Create,
                json!({ "timeSaid": said, "text": text }),
            );
            assert!(made_up(&call, &user(request)), "{request}: {said}");
        }
    }

    #[test]
    fn a_unit_the_user_said_and_an_hour_of_the_clock_pass() {
        for (request, said, text) in [
            ("Mets un minuteur de 10 minutes", "dix minutes", "Minuteur"),
            ("Un minuteur de 10min", "dix minutes", "Minuteur"),
            ("Un minuteur de 5 m", "5 minutes", "Minuteur"),
            ("Un minuteur de 10 minuttes", "10 minutes", "Minuteur"),
            ("minuteur 10 munites stp", "10 minutes", "Minuteur"),
            ("minuteur 90 minutes", "1h30", "Minuteur"),
            ("minuteur 10 mns", "10 minutes", "Minuteur"),
            ("Le four dans 2 eures", "dans 2 heures", "le four"),
            ("Un minuteur d'1h30", "une heure trente", "Minuteur"),
            ("Un minuteur d'un quart d'heure", "15 minutes", "Minuteur"),
            ("Set a timer for ten minutes", "dix minutes", "Minuteur"),
            ("Rappelle-moi le four à dix", "à dix heures", "le four"),
            ("Rappelle-moi le four pour dix", "dix heures", "le four"),
            ("Mets un minuteur de dix", "dix", "Minuteur"),
            ("Mets un minuteur", "", "Minuteur"),
            ("Un minuteur d'une heure trente", "90 minutes", "Minuteur"),
            ("Un minuteur jusqu'à 18:30", "18 h 30", "Minuteur"),
            (
                "Le matin à dix, Alex",
                "dans la matinée à dix heures",
                "Alex",
            ),
            ("In the morning at ten", "in the morning at 10h", "Alex"),
            (
                "Rappelle-moi à dix d'acheter un minuteur",
                "à dix heures",
                "Acheter un minuteur",
            ),
        ] {
            let call = call(
                RemindersTool::Create,
                json!({ "timeSaid": said, "text": text }),
            );
            assert!(!made_up(&call, &user(request)), "{request}: {said}");
        }
        let other = call(RemindersTool::Create, json!({ "text": "dix minutes" }));
        assert!(!made_up(&other, &user("Mets un minuteur de dix")));
    }

    #[test]
    fn the_answer_to_jarvis_question_gives_the_unit() {
        let asked = "Mets un minuteur de dix";
        let question = "En minutes ou en heures ?";
        let turns = dialogue(&[asked, question, "minutes"]);
        assert!(!made_up(&create("dix minutes"), &turns));
        assert!(made_up(&create("dix heures"), &turns));
        // The question named both, and the answer none.
        assert!(made_up(
            &create("dix heures"),
            &dialogue(&[asked, question, "oui"])
        ));
        let turns = dialogue(&[asked, "Dix minutes ?", "oui"]);
        assert!(!made_up(&create("dix minutes"), &turns));
    }

    #[test]
    fn a_number_the_user_never_said_is_made_up() {
        for (request, said) in [
            ("Un minuteur d'une dizaine de minutes", "vingt minutes"),
            ("Un minuteur d'une dizaine de minutes", "20 minutes"),
            ("Rappelle-moi dans quelques minutes", "dans 5 minutes"),
            ("Un minuteur de 1,5 heure", "5 heures"),
            ("Un minuteur de dix-neuf minutes", "dix minutes"),
            ("Un minuteur de deux heures", "trois heures"),
            ("Un minuteur de 1h30", "30 minutes"),
            ("Le four dans trois quarts d'heure", "dans trois heures"),
            ("Un minuteur de vingt-neuf minutes", "9 minutes"),
            ("Le four dans 5 à 10 minutes", "dans 10 minutes"),
        ] {
            assert!(made_up(&create(said), &user(request)), "{request}: {said}");
        }
    }

    #[test]
    fn the_users_number_written_another_way_passes() {
        for (request, said) in [
            (
                "Un minuteur d'une dizaine de minutes",
                "une dizaine de minutes",
            ),
            ("Un minuteur d'une dizaine de minutes", "10 minutes"),
            ("Un minuteur de dix minutes", "10 minutes"),
            ("Un minuteur de 10min", "dix minutes"),
            ("Set a ten minute timer", "dix minutes"),
            ("Un minuteur de neuf minutes", "9 minutes"),
            ("Un minuteur de 1,5 heure", "1.5 heure"),
            ("Un minuteur d'une heure et demie", "1 h 30"),
            ("Un minuteur d'un quart d'heure", "15 minutes"),
            ("Le thé dans une demi-heure", "dans 30 minutes"),
            ("Un minuteur de vingt et une minutes", "21 minutes"),
            (
                "mais un minuteur de une dizaine de minute stp",
                "une dizaine de minutes",
            ),
            ("Minuteur 19 minutes", "dix-neuf minutes"),
            ("minuteur 10 minutes stp", "un minuteur de 10 minutes"),
            ("minuteur diz minutes", "dix minutes"),
            ("Un minuteur d'une heure et demie", "90 minutes"),
            // An hour of the clock is not a delay.
            ("Rappelle-moi le thé ce soir", "à 20 heures"),
            // A running timer changed (JAR-636).
            ("En fait, mets plutôt cinq minutes.", "cinq minutes"),
            ("Mets le minuteur à une dizaine de minutes", "10 minutes"),
        ] {
            assert!(!made_up(&create(said), &user(request)), "{request}: {said}");
        }
    }

    #[test]
    fn the_new_length_of_a_change_passes_beside_the_old_one() {
        let asked = user("Passe le minuteur de 10 à 20 minutes");
        assert!(!made_up(&update("20 minutes"), &asked));
        let units = user("Passe de 10 minutes à 20 minutes");
        assert!(!made_up(&update("20 minutes"), &units));
        assert!(made_up(&update("10 minutes"), &units));
        assert!(made_up(&update("10 minutes"), &asked));
        assert!(made_up(&create("20 minutes"), &asked));
        let range = user("Mets plutôt 10 à 20 minutes");
        assert!(made_up(&update("20 minutes"), &range));
    }

    #[test]
    fn a_length_added_is_never_the_whole_new_one() {
        for (said, turns) in [
            ("5 minutes", &["rajoute 5 minutes"][..]),
            ("5 minutes", &["give me 5 more minutes"]),
            ("une heure", &["rajoute une heure"]),
            ("un quart d'heure", &["rajoute-moi un quart d'heure"]),
            ("half an hour", &["push it back half an hour"]),
            (
                "5 minutes",
                &[
                    "rajoute 5 minutes",
                    "Il passera à 15 minutes, d'accord ?",
                    "oui",
                ],
            ),
            (
                "5 minutes",
                &["i need more time", "How many minutes?", "make it 5 minutes"],
            ),
            (
                "5 minutes",
                &["rajoute 5 minutes", "Lequel ?", "le minuteur à 20 minutes"],
            ),
            (
                "une heure",
                &["prolonge le minuteur", "De combien ?", "une heure"],
            ),
            (
                "5 minutes",
                &["rajoute 5", "En minutes ou en heures ?", "minutes"],
            ),
            (
                "5 minutes",
                &["prolonge le minuteur", "De combien ?", "5 minutes"],
            ),
            (
                "5 minutes",
                &[
                    "prolonge le minuteur",
                    "De combien ?",
                    "allez, mets 5 minutes",
                ],
            ),
            (
                "5 minutes",
                &["prolonge le minuteur", "De 5 minutes ?", "oui"],
            ),
            (
                "5 minutes",
                &["c'est trop court", "J'ajoute 5 minutes ?", "oui"],
            ),
            (
                "5 minutes",
                &["mets du temps", "Combien de plus ?", "5 minutes"],
            ),
            (
                "5 minutes",
                &["extend my timer", "By how much?", "make it 5 minutes"],
            ),
            (
                "5 minutes",
                &["extend it", "How long should I extend it by?", "5 minutes"],
            ),
            (
                "5 minutes",
                &["give me more time", "How much?", "5 minutes"],
            ),
            (
                "5 minutes",
                &["rajoute 5 minutes", "À quel minuteur ?", "le premier"],
            ),
            (
                "5 minutes",
                &[
                    "rajoute 5 minutes",
                    "Celui qui sonne dans 8 minutes ?",
                    "oui",
                ],
            ),
            (
                "5 minutes",
                &[
                    "rajoute 5 minutes",
                    "Lequel ?",
                    "celui qui sonne dans 8 minutes",
                ],
            ),
        ] {
            assert!(is_added(&update(said), turns), "{turns:?}");
        }
    }

    #[test]
    fn a_whole_length_or_an_hour_is_not_added() {
        for (said, turns) in [
            ("5 minutes", &["réduis le minuteur à 5 minutes"][..]),
            ("5 minutes", &["mets plutôt 5 minutes"]),
            (
                "5 minutes",
                &["merci", "Veux-tu ajouter autre chose ?", "mets 5 minutes"],
            ),
            (
                "5 minutes",
                &[
                    "ajoute un minuteur de 10 minutes",
                    "Je l'annule ?",
                    "mets 5 minutes",
                ],
            ),
            (
                "5 minutes",
                &[
                    "ajoute un minuteur de 10 minutes",
                    "Je l'annule ?",
                    "non, 5 minutes",
                ],
            ),
            (
                "5 minutes",
                &[
                    "rajoute 10 minutes",
                    "C'est fait ?",
                    "non, mets-le à 5 minutes",
                ],
            ),
            (
                "5 minutes",
                &[
                    "prolonge le minuteur",
                    "De combien ?",
                    "mets-le à 5 minutes",
                ],
            ),
            (
                "5 minutes",
                &["raccourcis le minuteur", "À combien ?", "5 minutes"],
            ),
            (
                "5 minutes",
                &["repousse le rappel", "Dans combien de temps ?", "5 minutes"],
            ),
            (
                "5 minutes",
                &["rajoute 10 minutes", "Lequel ?", "non, mets-le à 5 minutes"],
            ),
            (
                "5 minutes",
                &[
                    "shorten it",
                    "How many minutes should it last?",
                    "make it 5 minutes",
                ],
            ),
            ("à 18 h", &["décale-le de 5 minutes, à 18 h"]),
            ("19h", &["décale le rappel de 18h à 19h"]),
            ("9h", &["décale le rappel de 8h à 9h"]),
            ("19 heures", &["décale le rappel pour 19h"]),
            ("9h", &["repousse le rappel pour 9h"]),
            ("7 heures", &["décale mon réveil pour 7 heures"]),
            ("8:30", &["push my reminder to 8:30"]),
            ("9h30", &["repousse le rappel, 9h30"]),
            (
                "9 heures",
                &["repousse le rappel", "Quel jour ?", "demain 9 heures"],
            ),
        ] {
            assert!(!is_added(&update(said), turns), "{turns:?}");
        }
        assert!(!is_added(
            &create("5 minutes"),
            &["ajoute un minuteur de 5 minutes"]
        ));
        assert!(!is_added(&create("5 minutes"), &["rajoute 5 minutes"]));
    }

    #[test]
    fn the_answer_to_jarvis_question_gives_the_number() {
        let turns = dialogue(&[
            "Mets un minuteur de dix",
            "En minutes ou en heures ?",
            "minutes",
        ]);
        assert!(!made_up(&create("dix minutes"), &turns));
        assert!(made_up(&create("vingt minutes"), &turns));
        let turns = dialogue(&["Mets un minuteur", "Dix minutes ?", "oui"]);
        assert!(!made_up(&create("dix minutes"), &turns));
    }
}
