//! What a call that changes a timer is told, against what the user asked.

use jarvis_protocol::{
    ChatMessage, PluginId, RequestedToolCall, ToolCall, ToolCallId, ToolContent,
};
use serde_json::{Value, json};

use super::{HOW_MUCH, Moved, REMINDER_CREATE, REMINDER_SNOOZE, REMINDER_UPDATE, moved};

mod calls;
mod open;

fn update(arguments: Value) -> ToolCall {
    ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new("jarvis.reminders"),
        tool: "reminders.update".to_owned(),
        arguments,
        decision: None,
        summary: None,
        label: None,
    }
}

/// The messages of `turns`, the user's and Jarvis's one after the other. A « ✓ »
/// before Jarvis's text is a change that ran.
fn dialogue(turns: &[&str]) -> Vec<ChatMessage> {
    let message = |(at, text): (usize, &&str)| {
        if at % 2 == 0 {
            let text = (*text).to_owned();
            return ChatMessage::User(vec![ToolContent::Text { text }]);
        }
        let ran = RequestedToolCall {
            id: "p1".to_owned(),
            name: REMINDER_UPDATE.to_owned(),
            arguments: "{}".to_owned(),
        };
        ChatMessage::Assistant {
            text: text.trim_start_matches('✓').to_owned(),
            tool_calls: text.starts_with('✓').then_some(ran).into_iter().collect(),
        }
    };
    turns.iter().enumerate().map(message).collect()
}

/// The words a call with a date alone is told to write.
fn dictated(turns: &[&str]) -> Option<String> {
    let call = update(json!({ "id": "r1", "at": "2026-12-26T03:02" }));
    match moved(&call, &dialogue(turns)) {
        Moved::Wrong(told) => {
            let words = told.split_once("timeSaid \"")?.1.split_once('"')?.0;
            // The call it is told to make is not refused again.
            let retried = update(json!({ "id": "r1", "timeSaid": words }));
            assert!(!matches!(
                moved(&retried, &dialogue(turns)),
                Moved::Wrong(_)
            ));
            Some(words.to_owned())
        }
        Moved::Right | Moved::Untold => None,
    }
}

/// The end the model works out is never taken when the request gives the
/// length: it read an old end, or dropped its seconds.
#[test]
fn the_model_is_given_the_words_to_write() {
    for (turns, words) in [
        (&["rajoute 5 minutes"][..], "rajoute 5 minutes"),
        (&["enleve 2 minutes"], "enlève 2 minutes"),
        (
            &["prolonge le minuteur", "Combien de minutes ?", "5 minutes"],
            "rajoute 5 minutes",
        ),
        (
            &[
                "prolonge",
                "Les pâtes ou le riz ?",
                "le riz",
                "De combien ?",
                "5 minutes",
            ],
            "rajoute 5 minutes",
        ),
        (
            &[
                "prolonge",
                "Lequel ?",
                "riz",
                "Dis-moi de combien.",
                "5 minutes",
            ],
            "rajoute 5 minutes",
        ),
        (
            &[
                "prolonge",
                "Lequel ?",
                "20 minutes",
                "De combien ?",
                "5 minutes",
            ],
            "rajoute 5 minutes",
        ),
        (
            &["raccourcis le minuteur", "De combien ?", "5 minutes"],
            "enlève 5 minutes",
        ),
        (
            &["rajoute 5 minutes", "Lequel ?", "le minuteur de 20 minutes"],
            "rajoute 5 minutes",
        ),
        (
            &["rajoute 5 minutes", "Lequel ?", "le premier"],
            "rajoute 5 minutes",
        ),
        (
            &[
                "prolonge",
                "De combien ?",
                "5 minutes",
                "Lequel ?",
                "celui de 20 minutes",
            ],
            "rajoute 5 minutes",
        ),
        (&["réduis-le à 5 minutes"], "5 minutes"),
        (
            &["raccourcis le minuteur", "À combien ?", "5 minutes"],
            "5 minutes",
        ),
        (
            &[
                "raccourcis le minuteur",
                "Combien de minutes doit-il durer ?",
                "5 minutes",
            ],
            "5 minutes",
        ),
        (
            &["prolonge", "De combien ?", "20 minutes en tout"],
            "20 minutes",
        ),
        (
            &["rajoute 5 minutes", "C'est bon ?", "non, mets 20 minutes"],
            "20 minutes",
        ),
        (&["en fait 20 minutes"], "20 minutes"),
    ] {
        assert_eq!(dictated(turns).as_deref(), Some(words), "{turns:?}");
    }
}

/// Jarvis asks in its own words, and with no question mark.
#[test]
fn a_length_answers_whatever_words_ask_for_it() {
    for (turns, words) in [
        (
            &[
                "prolonge le minuteur",
                "Pour le prolonger, dis-moi de combien de temps tu veux l'allonger.",
                "5 minutes",
            ][..],
            "rajoute 5 minutes",
        ),
        (
            &[
                "prolonge le minuteur",
                "Dis-moi de combien de minutes tu veux l'étendre.",
                "de 5 minutes",
            ],
            "rajoute 5 minutes",
        ),
        (
            &[
                "prolonge",
                "Dis-moi lequel.",
                "les pâtes",
                "Dis-moi de combien.",
                "5 minutes",
            ],
            "rajoute 5 minutes",
        ),
        (
            &[
                "prolonge le minuteur",
                "Dis-moi à combien le mettre.",
                "20 minutes",
            ],
            "rajoute 20 minutes",
        ),
        (
            &["prolonge le minuteur", "Dis-moi.", "mets-le à 20 minutes"],
            "20 minutes",
        ),
        (
            &["prolonge le minuteur", "De combien ?", "une heure"],
            "rajoute 60 minutes",
        ),
        (
            &["décale-le plus tôt", "De combien ?", "10 minutes"],
            "enlève 10 minutes",
        ),
        (
            &[
                "prolonge",
                "D'accord. De combien de minutes veux-tu le prolonger ?",
                "5 minutes",
            ],
            "rajoute 5 minutes",
        ),
        (
            &[
                "mets un minuteur de dix minutes",
                "✓C'est fait.",
                "non, plutôt cinq",
            ],
            "5 minutes",
        ),
        (
            &[
                "minuteur 10 minutes",
                "✓C'est parti. Autre chose ?",
                "non 5 stp",
            ],
            "5 minutes",
        ),
    ] {
        assert_eq!(dictated(turns).as_deref(), Some(words), "{turns:?}");
    }
}

/// A length read wrong here would be forced on the model.
#[test]
fn what_may_be_something_else_is_left_to_the_model() {
    let done = "✓C'est fait. Autre chose ?";
    for turns in [
        &["repousse le rappel à 9h30"][..],
        &["décale le rappel de 8h à 9h"],
        &["décale-le de 5 minutes, à 18 h"],
        &["encore 5 minutes"],
        &[
            "rajoute 5 minutes",
            done,
            "décale le rappel du dentiste à demain",
        ],
        &[
            "rajoute 5 minutes",
            done,
            "repousse le rappel du dentiste à midi",
        ],
        &["rajoute 5 minutes", done, "annule ça"],
        &[
            "minuteur 10 minutes",
            done,
            "décale le rappel du dentiste à demain",
        ],
        &["rajoute 5 minutes", done, "20 minutes"],
        &[
            "raccourcis le minuteur",
            "Lequel ?",
            "le minuteur de 20 minutes",
        ],
        &[
            "renomme le minuteur",
            "Lequel ?",
            "le minuteur de 20 minutes",
        ],
        &["prolonge", "Lequel et de combien ?", "celui de 20 minutes"],
        &[
            "modifie-le",
            "Prolonger ou changer sa durée ?",
            "20 minutes",
        ],
        &["prolonge le minuteur", "12 minutes, déjà ?", "oui"],
        &[
            "ne prolonge pas le minuteur",
            "De combien alors ?",
            "5 minutes",
        ],
        &["rajoute 5 minutes", "Lequel ?", "le riz, mais 10 minutes"],
        &["rajoute 5 minutes", "Lequel ?", "annule"],
        &[
            "mets un minuteur de 10 minutes",
            "✓Lancé. De combien le prolonger ?",
            "mets 5",
        ],
        &[
            "rajoute du lait à la liste",
            "✓C'est noté.",
            "décale le dentiste à demain",
        ],
        &[
            "rajoute 5 minutes",
            "Lequel et de combien ?",
            "celui de 20 minutes",
        ],
        &[
            "change-le",
            "Combien de minutes en plus ?",
            "mets 5 minutes",
        ],
        &["rajoute 5 minutes, non 10"],
        &[
            "rappelle-moi à 10 heures",
            "✓C'est fait.",
            "non, plutôt cinq",
        ],
        &["rajoute 5 minutes", "Je rajoute 5 minutes ?", "non"],
    ] {
        assert_eq!(dictated(turns), None, "{turns:?}");
    }
}

#[test]
fn the_words_that_run_are_those_of_the_request() {
    let check = |said: &str, turns: &[&str]| {
        moved(
            &update(json!({ "id": "r1", "timeSaid": said })),
            &dialogue(turns),
        )
    };
    let more = ["prolonge le minuteur", "De combien ?", "5 minutes"];
    for right in [
        "rajoute 5 minutes",
        "prolonge de 5 minutes",
        "5 minutes de plus",
    ] {
        assert_eq!(check(right, &more), Moved::Right, "{right}");
    }
    for wrong in [
        "enlève 5 minutes",
        "rajoute 10 minutes",
        "5 minutes",
        "à 3 h 02",
    ] {
        assert!(matches!(check(wrong, &more), Moved::Wrong(_)), "{wrong}");
    }
    let whole = ["mets-le à 5 minutes"];
    assert!(matches!(
        check("rajoute 5 minutes", &whole),
        Moved::Wrong(_)
    ));
    assert_eq!(check("5 minutes", &whole), Moved::Right);
    let fixed = ["rajoute 5 minutes, non 10"];
    assert_eq!(check("rajoute 10 minutes", &fixed), Moved::Right);
    assert_ne!(check("rajoute 15 minutes", &fixed), Moved::Right);
    // The unit is the one of the timer just asked for.
    let bare = [
        "mets un minuteur de dix minutes",
        "✓C'est fait.",
        "non, plutôt cinq",
    ];
    assert!(matches!(check("cinq", &bare), Moved::Wrong(told) if told.contains("5 minutes")));
    assert_eq!(check("cinq minutes", &bare), Moved::Right);
    assert_ne!(check("cinq heures", &bare), Moved::Right);
    let total = [
        "modifie-le",
        "Tu veux prolonger ou changer ?",
        "20 minutes en tout",
    ];
    assert_eq!(check("20 minutes", &total), Moved::Right);
}

/// « Prolonge le minuteur », then a length: whatever Jarvis said between the
/// two, it is that much more, never a length counted from now.
#[test]
fn a_length_after_a_request_for_more_is_never_set_from_now() {
    for between in [
        "Je peux créer un nouveau minuteur qui prolonge la durée totale. Veux-tu que je prolonge \
         le minuteur actuel de combien de minutes ?",
        "Veux-tu préciser de combien de minutes tu veux prolonger le minuteur ?",
        "Je le prolonge de 20 minutes supplémentaires. Le minuteur est prolongé jusqu'à 06:46.",
        "Dis-moi si c'est bon ou si tu veux une autre durée.",
        "Combien de temps doit durer le minuteur ?",
        "Combien de temps veux-tu ?",
        "Quelle durée ?",
        "Je t'écoute.",
        "",
    ] {
        for (answer, minutes) in [
            ("5 minutes", 5),
            ("de 5 minutes", 5),
            ("mets 5 minutes", 5),
            ("euh 5 minuttes stp", 5),
            ("une heure", 60),
            ("1h30", 90),
        ] {
            for (request, verb) in [
                ("prolonge le minuteur", "rajoute"),
                ("prolonge le minuteur pour Paul", "rajoute"),
                ("raccourcis le minuteur", "enlève"),
            ] {
                let turns = [request, between, answer];
                let words = format!("{verb} {minutes} minutes");
                assert_eq!(dictated(&turns), Some(words), "{turns:?}");
                let bare = update(json!({ "id": "r1", "timeSaid": answer }));
                let told = moved(&bare, &dialogue(&turns));
                assert!(matches!(told, Moved::Wrong(_)), "{turns:?}: {told:?}");
            }
        }
    }
}

/// « Prolonge le minuteur » alone: the model added ten or twenty minutes of its
/// own. Only the user can say how much.
#[test]
fn a_request_for_more_with_no_length_changes_nothing() {
    let call = |tool: &str| ToolCall {
        tool: tool.to_owned(),
        ..update(json!({ "id": "r1", "at": "2026-12-26T03:02", "minutes": 20 }))
    };
    let told = |tool: &str, turns: &[&str]| moved(&call(tool), &dialogue(turns));
    let asks = |told: &Moved| matches!(told, Moved::Wrong(told) if *told == HOW_MUCH);
    for turns in [
        &["prolonge le minuteur"][..],
        &["prolonge un peu le minuteur stp"],
        &["prolonge le minuteur pour Paul"],
        &["raccourcis le minuteur"],
        &["prolonge le minuteur", "Lequel ?", "celui des pâtes"],
        &["prolonge le minuteur", "Lequel ?", "20 minutes"],
        &["prolonge le minuteur", "Dis-moi.", "celui de 20 minutes"],
        &[
            "prolonge le minuteur",
            "Dis-moi.",
            "celui de la cuisson du riz",
        ],
        &["prolonge le minuteur", "De combien ?", "quelques minutes"],
        &["prolonge le minuteur", "De combien ?", "5 ou 10 minutes"],
    ] {
        for tool in [REMINDER_UPDATE, REMINDER_CREATE, REMINDER_SNOOZE] {
            // What answers Jarvis may be about a new timer.
            if tool == REMINDER_CREATE && turns.len() > 1 {
                continue;
            }
            let told = told(tool, turns);
            assert!(asks(&told), "{tool} {turns:?}: {told:?}");
        }
    }
    // « Repousse le rappel » that rings is postponed by ten minutes.
    let later = &["repousse le rappel"][..];
    assert!(asks(&told(REMINDER_UPDATE, later)));
    assert_eq!(told(REMINDER_SNOOZE, later), Moved::Untold);
    for turns in [
        &["prolonge le minuteur jusqu'à midi"][..],
        &["ne prolonge pas le minuteur"],
        &["repousse le rappel du dentiste à demain"],
        &["prolonge le minuteur", "De combien ?", "laisse tomber"],
        &["prolonge le minuteur", "Je rajoute 5 minutes ?", "oui"],
        &["ajoute un minuteur en plus"],
        &["ajoute du lait à la liste"],
    ] {
        for tool in [REMINDER_UPDATE, REMINDER_CREATE, REMINDER_SNOOZE] {
            assert_eq!(told(tool, turns), Moved::Untold, "{tool} {turns:?}");
        }
    }
    let renamed = update(json!({ "id": "r1", "text": "Pâtes" }));
    assert_eq!(
        moved(&renamed, &dialogue(&["prolonge le minuteur"])),
        Moved::Untold
    );
}

/// An hour asked for with a reminder to move goes through `at`.
#[test]
fn an_hour_is_no_length_to_add() {
    for turns in [
        &["repousse le rappel", "À quelle heure ?", "9 heures"][..],
        &["repousse le rappel", "Dis-moi à quelle heure.", "9h30"],
        &["repousse le rappel", "Dis-moi quand.", "à 18 h"],
        &["décale le rappel", "Quel horaire ?", "9 heures"],
        &["décale le rappel", "Je t'écoute.", "9 heures"],
        &["décale le rappel", "Je t'écoute.", "2 heures"],
        &["décale le dentiste", "Je t'écoute.", "18 heures"],
        &["avance le dentiste", "Je t'écoute.", "18 heures"],
        &["décale-le", "Quelle est la nouvelle heure ?", "9 heures"],
    ] {
        assert_eq!(dictated(turns), None, "{turns:?}");
        let call = update(json!({ "id": "r1", "at": "2026-12-26T09:00" }));
        assert_eq!(moved(&call, &dialogue(turns)), Moved::Untold, "{turns:?}");
    }
}

/// « Ajoute-les » is about the length given just before.
#[test]
fn an_answer_about_the_length_settles_it() {
    let either = "Dis-moi si je les ajoute ou si c'est la durée totale.";
    for (length, answer, words) in [
        ("5 minutes", "ajoute-les", Some("rajoute 5 minutes")),
        ("mets 5 minutes", "ajoute les !", Some("rajoute 5 minutes")),
        ("5 minutes", "de plus", Some("rajoute 5 minutes")),
        ("5 minutes", "en tout", None),
        ("5 minutes", "oui", None),
        ("5 minutes", "rajoute du temps", None),
    ] {
        let turns = [
            "prolonge le minuteur",
            "Je t'écoute.",
            length,
            either,
            answer,
        ];
        assert_eq!(dictated(&turns).as_deref(), words, "{turns:?}");
    }
    // No request for more came before that length.
    assert_eq!(
        dictated(&["5 minutes", "✓C'est lancé.", "ajoute-les"]),
        None
    );
    let named = [
        "prolonge le minuteur",
        "Dis-moi.",
        "celui de 20 minutes",
        "Ok.",
        "5 minutes",
    ];
    assert_eq!(dictated(&named).as_deref(), Some("rajoute 5 minutes"));
    let new = [
        "prolonge le minuteur",
        "De combien ?",
        "mets un minuteur de 10 minutes",
    ];
    assert_eq!(dictated(&new), None);
}

/// What a choice, a yes or a new request comes to once a length was given.
#[test]
fn an_answer_that_settles_nothing_dictates_nothing_wrong() {
    let start = ["prolonge le minuteur", "De combien ?", "10 minutes"];
    let after = |rest: &[&str]| dictated(&[&start[..], rest].concat());
    for (question, answer, words) in [
        ("Je rajoute 10 minutes ?", "oui", None),
        ("Tu veux enlever 10 minutes ?", "oui", None),
        (
            "Je rajoute 10 minutes ?",
            "non, 30 minutes en tout",
            Some("30 minutes"),
        ),
        ("Je rajoute 10 minutes. Autre chose ?", "oui", None),
        ("Tu veux ajouter un autre minuteur ?", "oui", None),
        ("Tu veux en faire la durée totale ?", "oui", None),
        (
            "Je les ajoute ou c'est la durée totale ?",
            "30 minutes en tout",
            Some("30 minutes"),
        ),
        ("J'ajoute un autre minuteur de 10 minutes ?", "oui", None),
        ("✓C'est fait. Autre chose ?", "rajoute du temps", None),
        ("✓C'est fait.", "raccourcis le minuteur du riz", None),
        (
            "✓C'est fait. Autre chose ?",
            "prolonge aussi le minuteur du riz",
            None,
        ),
    ] {
        assert_eq!(
            after(&[question, answer]).as_deref(),
            words,
            "{question} {answer}"
        );
    }
    let check = |question: &str, answer: &str, said: &str| {
        let turns = [&start[..], &[question, answer]].concat();
        moved(
            &update(json!({ "id": "r1", "timeSaid": said })),
            &dialogue(&turns),
        )
    };
    let whole = check("Tu veux en faire la durée totale ?", "oui", "10 minutes");
    assert!(!matches!(whole, Moved::Wrong(_)), "{whole:?}");
    let named = ["prolonge le minuteur", "Lequel ?", "celui de 20 minutes"];
    for rest in [
        ["Tu veux l'allonger ou le raccourcir ?", "l'allonger"],
        ["Tu veux le prolonger ?", "oui"],
    ] {
        assert_eq!(dictated(&[&named[..], &rest].concat()), None, "{rest:?}");
    }
}

/// A new request after a change that is done, or after a question, is not about
/// it.
#[test]
fn a_new_request_after_a_change_is_free() {
    for done in [
        "✓C'est fait.",
        "✓C'est fait. Autre chose ?",
        "✓J'ai ajouté 5 minutes.",
        "Je les ajoute ou c'est la durée totale ?",
    ] {
        for new in [
            "rappelle-moi le dentiste à midi",
            "rappelle-moi ce soir de sortir le chien",
            "décale le rappel du dentiste à demain",
        ] {
            let turns = [
                "prolonge le minuteur",
                "De combien ?",
                "5 minutes",
                done,
                new,
            ];
            let mut call = update(json!({ "id": "r2", "at": "2026-12-27T12:00" }));
            assert_eq!(moved(&call, &dialogue(&turns)), Moved::Untold, "{turns:?}");
            REMINDER_CREATE.clone_into(&mut call.tool);
            assert_eq!(moved(&call, &dialogue(&turns)), Moved::Untold, "{turns:?}");
        }
    }
}

/// « Une heure » is a length for a timer, and what asks how much is read when
/// Jarvis says something else after it.
#[test]
fn how_much_is_read_through_what_jarvis_adds() {
    let call = update(json!({ "id": "r1", "at": "2026-12-26T03:02" }));
    let turns = ["décale le minuteur", "Je t'écoute.", "une heure"];
    assert!(matches!(moved(&call, &dialogue(&turns)), Moved::Wrong(_)));
    let mut messages = dialogue(&["prolonge le minuteur", "De combien ?", "5 minutes"]);
    let mut later = messages[1].clone();
    if let ChatMessage::Assistant { text, .. } = &mut later {
        "Dis-moi.".clone_into(text);
    }
    messages.insert(2, later);
    let told = moved(&call, &messages);
    assert!(
        matches!(&told, Moved::Wrong(told) if told.contains("rajoute 5 minutes")),
        "{told:?}"
    );
}

/// « C'est fait. » ends a request: the next one is read alone.
#[test]
fn a_finished_request_is_not_read_again() {
    let turns = [
        "prolonge le minuteur",
        "De combien ?",
        "5 minutes",
        "✓C'est fait.",
        "minuteur 10 minutes",
        "✓C'est lancé.",
        "non, 15 minutes",
    ];
    let whole = update(json!({ "id": "r1", "timeSaid": "15 minutes" }));
    assert_eq!(moved(&whole, &dialogue(&turns)), Moved::Right);
    // That much more, or in all: only the user knows.
    for start in [&turns[..3], &["prolonge le minuteur de 5 minutes"]] {
        for answer in ["15 minutes", "non, 15 minutes"] {
            let bare = [start, &["✓C'est fait.", answer]].concat();
            let told = moved(&whole, &dialogue(&bare));
            assert!(matches!(told, Moved::Wrong(_)), "{bare:?}: {told:?}");
            assert_eq!(dictated(&bare), None, "{bare:?}");
        }
    }
    let named = [&turns[..4], &["le 20 minutes", "D'accord.", "15 minutes"]].concat();
    assert_eq!(moved(&whole, &dialogue(&named)), Moved::Right);
}

/// A note follows the user's words in the same message.
#[test]
fn a_note_after_the_words_changes_nothing() {
    let call = update(json!({ "id": "r1", "at": "2026-12-26T03:02" }));
    let noted = |turns: &[&str]| {
        let mut messages = dialogue(turns);
        if let Some(ChatMessage::User(parts)) = messages.last_mut() {
            parts.push(ToolContent::Text {
                text: "[Jarvis: the answers above are from earlier]".to_owned(),
            });
        }
        moved(&call, &messages)
    };
    let more = noted(&["prolonge le minuteur", "De combien ?", "5 minutes"]);
    assert!(matches!(more, Moved::Wrong(told) if told.contains("rajoute 5 minutes")));
    let hour = [
        "mets un minuteur de dix minutes",
        "✓C'est fait.",
        "non, plutôt cinq",
        "✓C'est fait.",
        "repousse le rappel du dentiste à 9 heures",
    ];
    assert_eq!(noted(&hour), Moved::Untold);
}
