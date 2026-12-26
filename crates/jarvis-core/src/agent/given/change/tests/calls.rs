//! The calls a request allows beside a change: a creation, and the same change
//! twice.

use jarvis_protocol::{ChatMessage, RequestedToolCall, ToolCall};
use serde_json::json;

use super::super::{Moved, REMINDER_CREATE, is_repeated, moved};
use super::{dialogue, update};

/// The creation of a timer of five minutes.
fn create() -> ToolCall {
    ToolCall {
        tool: REMINDER_CREATE.to_owned(),
        ..update(json!({ "text": "Minuteur", "timeSaid": "5 minutes" }))
    }
}

/// The model created a second timer of five minutes.
#[test]
fn time_added_creates_no_timer() {
    let refused = |turns: &[&str]| matches!(moved(&create(), &dialogue(turns)), Moved::Wrong(_));
    assert!(refused(&["rajoute 5 minutes"]));
    assert!(refused(&[
        "prolonge le minuteur",
        "Je peux créer un nouveau minuteur. De combien ?",
        "5 minutes"
    ]));
    assert!(refused(&[
        "prolonge",
        "Lequel ?",
        "le minuteur de 20 minutes"
    ]));
    assert!(refused(&[
        "prolonge le minuteur",
        "Dis-moi de combien.",
        "5 minutes"
    ]));
    assert!(refused(&[
        "prolonge le minuteur",
        "Je t'écoute.",
        "5 minutes"
    ]));
    assert!(!refused(&[
        "prolonge le minuteur",
        "Aucun minuteur ne tourne.",
        "5 minutes"
    ]));
}

/// A new timer the user wants, or needs since none runs, is created.
#[test]
fn a_new_timer_is_still_created() {
    let refused = |turns: &[&str]| matches!(moved(&create(), &dialogue(turns)), Moved::Wrong(_));
    assert!(!refused(&["minuteur 5 minutes"]));
    for turns in [
        [
            "ajoute un minuteur en plus",
            "Combien de temps ?",
            "5 minutes",
        ],
        [
            "prolonge le minuteur",
            "Aucun minuteur ne tourne. Combien de temps ?",
            "5 minutes",
        ],
        [
            "prolonge",
            "Il est déjà terminé. Tu veux en relancer un ?",
            "oui, 5 minutes",
        ],
        [
            "prolonge le minuteur",
            "Le minuteur a déjà sonné. Je relance ?",
            "oui 5 minutes",
        ],
        [
            "prolonge le minuteur",
            "Le minuteur n'est plus actif. De combien de minutes ?",
            "5 minutes",
        ],
        [
            "prolonge le minuteur",
            "Je ne vois aucune minuterie. Combien de minutes ?",
            "5 minutes",
        ],
        [
            "prolonge le minuteur",
            "Il n'y a rien en cours. De combien ?",
            "5 minutes",
        ],
        [
            "prolonge le minuteur",
            "Il n'existe pas de timer en cours.",
            "5 minutes",
        ],
        [
            "prolonge le minuteur",
            "Je ne trouve rien. Combien ?",
            "5 minutes",
        ],
        [
            "prolonge le minuteur",
            "Tu en veux un nouveau ?",
            "5 minutes",
        ],
        [
            "ajoute des pâtes à la liste",
            "Combien de temps de cuisson ?",
            "5 minutes",
        ],
    ] {
        assert!(!refused(&turns), "{turns:?}");
    }
    let none = "Aucun minuteur ne tourne.";
    assert!(!refused(&[
        "prolonge le minuteur",
        none,
        "mets un minuteur de 5 minutes"
    ]));
    assert!(!refused(&[
        "prolonge le minuteur",
        none,
        "minuteur 5 minutes"
    ]));
}

/// Asked twice in one turn, « rajoute cinq minutes » would add ten.
#[test]
fn a_length_is_added_once_a_turn() {
    let call = |id: &str, said: &str| update(json!({ "id": id, "timeSaid": said }));
    let answered = |text: &str| {
        let mut messages = dialogue(&["rajoute 5 minutes"]);
        messages.push(ChatMessage::Assistant {
            text: String::new(),
            tool_calls: vec![RequestedToolCall {
                id: "a".to_owned(),
                name: "reminders.update".to_owned(),
                arguments: json!({ "id": "r1", "timeSaid": "rajoute 5 minutes" }).to_string(),
            }],
        });
        messages.push(ChatMessage::Tool {
            call_id: "a".to_owned(),
            text: text.to_owned(),
        });
        messages
    };
    let again = call("r1", "5 minutes de plus");
    let mut done = answered("Reminder updated: was « Minuteur »");
    assert!(is_repeated(&again, &[], &done));
    assert!(!is_repeated(&call("r2", "rajoute 5 minutes"), &[], &done));
    assert!(!is_repeated(&call("r1", "20 minutes"), &[], &done));
    for failed in [
        "Not run. Nothing was changed.",
        "the plugin refused the call: text",
    ] {
        assert!(!is_repeated(&again, &[], &answered(failed)), "{failed}");
    }
    done.extend(dialogue(&["rajoute encore 5 minutes"]));
    assert!(!is_repeated(&again, &[], &done), "a new request");
    assert!(is_repeated(
        &again,
        &[("b".to_owned(), again.clone())],
        &done
    ));
}
