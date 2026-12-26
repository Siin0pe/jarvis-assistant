//! The length of a delay comes from the user, as its unit does (`unit.rs`): a
//! tool that takes their own words for it (`timeSaid`) is not run with
//! « vingt minutes » for « une dizaine de minutes » (JAR-526).

use jarvis_protocol::said_length::{self, Change};
use jarvis_protocol::{ChatMessage, ToolCall};

use super::request::{self, Part};
use super::unit;

/// The tool that creates a reminder, a timer included.
pub(super) const REMINDER_CREATE: &str = "reminders.create";

/// The tool that changes a reminder, a running timer included.
pub(super) const REMINDER_UPDATE: &str = "reminders.update";

/// The tool that makes a reminder that rang ring again.
pub(super) const REMINDER_SNOOZE: &str = "reminders.snooze";

/// Whether `call` gives a delay of a length the request does not say. The
/// whole lengths are compared: « 30 minutes » is no « 1h30 ».
pub(super) fn made_up(call: &ToolCall, messages: &[ChatMessage]) -> bool {
    unit::delay(call, messages).is_some_and(|said| {
        // « Passe-le de dix à vingt minutes » gives the old length too, which is no
        // answer.
        let changes = call.tool == REMINDER_UPDATE;
        let gives = |text: &str| {
            changes
                .then(|| said_length::is_the_new_length(text, said))
                .flatten()
                .unwrap_or_else(|| said_length::gives(text, said))
        };
        !request::says(messages, gives, gives)
    })
}

/// Whether `call` gives, as the whole new length of a timer, the one the
/// request adds or takes off: « rajoute cinq minutes » became « 5 minutes »,
/// and a timer of twenty minutes rang fifteen minutes too early.
pub(super) fn added(call: &ToolCall, messages: &[ChatMessage]) -> bool {
    let said = call.arguments.get(unit::TIME_SAID);
    let Some(said) = said.and_then(|said| said.as_str()) else {
        return false;
    };
    // « Rajoute cinq minutes » is what the plugin wants.
    if call.tool != REMINDER_UPDATE || said_length::shift(said).is_some() {
        return false;
    }
    // « Une heure » may be one of the clock: the request says it is added.
    if unit::delay(call, messages).is_none() {
        let tied = |text: &str| said_length::is_tied(text, said);
        let answers = |text: &str| asks_how_much(text) || tied(text);
        if !request::says(messages, tied, answers) {
            return false;
        }
    }
    let parts = request::parts(messages);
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

/// Questions whose answer is a whole length from now.
const WHOLE_QUESTIONS: &[&str] = &[
    "à combien",
    "jusqu",
    "nouvelle durée",
    "durée totale",
    "au total",
    "en tout",
    "dans combien",
    "to how long",
    "new length",
    "in total",
    "doit-il durer",
    "qu'il dure",
    "should it last",
    "should it be",
    "in how",
];

/// Whether `question` asks for the whole new length, whatever the user first
/// asked: « Raccourcis le minuteur », « À combien de minutes ? ». An answer
/// may say it too: « vingt minutes en tout ».
pub(super) fn asks_for_a_whole(question: &str) -> bool {
    let question = question.to_lowercase().replace('\u{2019}', "'");
    WHOLE_QUESTIONS.iter().any(|asked| question.contains(asked))
}

/// Whether `question` asks how much to add or take off, or proposes it: « De
/// combien ? », « De cinq minutes ? ».
pub(super) fn asks_how_much(question: &str) -> bool {
    let question = question.to_lowercase();
    ["combien", "how much", "how many", "how long"]
        .iter()
        .any(|asked| question.contains(asked))
        || ["de ", "d'", "d\u{2019}", "by "]
            .iter()
            .any(|start| question.starts_with(start))
}

/// Whether `answer` gives where the length ends up: « mets-le à dix minutes ».
pub(super) fn reaches(answer: &str) -> bool {
    answer
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| ["à", "a", "to", "dans", "in"].contains(&word))
}

#[cfg(test)]
mod tests {
    use jarvis_protocol::{ChatMessage, PluginId, ToolCall, ToolCallId, ToolContent};
    use serde_json::json;

    use super::{added, made_up};

    fn create(time_said: &str) -> ToolCall {
        ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new("jarvis.reminders"),
            tool: "reminders.create".to_owned(),
            arguments: json!({ "timeSaid": time_said, "text": "Minuteur" }),
            decision: None,
            summary: None,
            label: None,
        }
    }

    fn user(text: &str) -> ChatMessage {
        ChatMessage::User(vec![ToolContent::Text {
            text: text.to_owned(),
        }])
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
            assert!(
                made_up(&create(said), &[user(request)]),
                "{request}: {said}"
            );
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
            assert!(
                !made_up(&create(said), &[user(request)]),
                "{request}: {said}"
            );
        }
    }

    #[test]
    fn the_new_length_of_a_change_passes_beside_the_old_one() {
        let asked = [user("Passe le minuteur de 10 à 20 minutes")];
        assert!(!made_up(&update("20 minutes"), &asked));
        let units = [user("Passe de 10 minutes à 20 minutes")];
        assert!(!made_up(&update("20 minutes"), &units));
        assert!(made_up(&update("10 minutes"), &units));
        assert!(made_up(&update("10 minutes"), &asked));
        assert!(made_up(&create("20 minutes"), &asked));
        let range = [user("Mets plutôt 10 à 20 minutes")];
        assert!(made_up(&update("20 minutes"), &range));
    }

    fn update(time_said: &str) -> ToolCall {
        ToolCall {
            tool: "reminders.update".to_owned(),
            ..create(time_said)
        }
    }

    /// The messages of `turns`, the user's and Jarvis's one after the other.
    fn dialogue(turns: &[&str]) -> Vec<ChatMessage> {
        turns
            .iter()
            .enumerate()
            .map(|(at, text)| {
                if at % 2 == 0 {
                    return user(text);
                }
                ChatMessage::Assistant {
                    text: (*text).to_owned(),
                    tool_calls: Vec::new(),
                }
            })
            .collect()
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
            assert!(added(&update(said), &dialogue(turns)), "{turns:?}");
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
            assert!(!added(&update(said), &dialogue(turns)), "{turns:?}");
        }
        let one_more = dialogue(&["ajoute un minuteur de 5 minutes"]);
        assert!(!added(&create("5 minutes"), &one_more));
        assert!(!added(
            &create("5 minutes"),
            &dialogue(&["rajoute 5 minutes"])
        ));
    }

    #[test]
    fn the_answer_to_jarvis_question_gives_the_number() {
        let question = |text: &str| ChatMessage::Assistant {
            text: text.to_owned(),
            tool_calls: Vec::new(),
        };
        let messages = [
            user("Mets un minuteur de dix"),
            question("En minutes ou en heures ?"),
            user("minutes"),
        ];
        assert!(!made_up(&create("dix minutes"), &messages));
        assert!(made_up(&create("vingt minutes"), &messages));
        let messages = [
            user("Mets un minuteur"),
            question("Dix minutes ?"),
            user("oui"),
        ];
        assert!(!made_up(&create("dix minutes"), &messages));
    }
}
