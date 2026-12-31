use std::collections::HashMap;
use std::sync::Arc;

use jarvis_protocol::{
    Awaits, Lang, ModelProfileId, PluginId, SessionId, Timestamp, ToolCall, ToolCallId,
    ToolOutcome, ToolResult, Turn, TurnId, TurnStatus, UserInput,
};
use serde_json::json;

use super::{Pending, read};
use crate::sessions::OpenSession;

const STUDY: &str = "jarvis.study";
const ANSWER: &str = "study.quiz_answer";

fn owners(plugin: &str) -> HashMap<String, PluginId> {
    HashMap::from([(ANSWER.to_owned(), PluginId::new(plugin))])
}

fn awaits(question: &str) -> Awaits {
    Awaits {
        tool: ANSWER.to_owned(),
        arguments: json!({ "quizId": "q1" }),
        question: Some(question.to_owned()),
    }
}

/// A turn of one call of `tool` of `plugin`, ended as `outcome`.
fn turn(plugin: &str, tool: &str, outcome: ToolOutcome, awaits: Option<Awaits>) -> Turn {
    Turn {
        id: TurnId::new("t1"),
        session_id: SessionId::new("s1"),
        input: UserInput::Text {
            text: "Interroge-moi.".to_owned(),
            attachments: None,
        },
        lang: Lang::Fr,
        output: "Qui a écrit ?".to_owned(),
        status: TurnStatus::Done,
        tool_calls: vec![ToolCall {
            id: ToolCallId::new("c1"),
            plugin_id: PluginId::new(plugin),
            tool: tool.to_owned(),
            arguments: json!({}),
            decision: None,
            summary: None,
            label: None,
        }],
        tool_results: vec![ToolResult {
            call_id: ToolCallId::new("c1"),
            content: Vec::new(),
            outcome,
            undo: None,
            awaits,
            receipt: None,
            recorded: None,
            names: None,
        }],
        latency: None,
        started_at_ms: Timestamp::new(0),
        ended_at_ms: None,
    }
}

fn asked() -> Turn {
    turn(
        STUDY,
        "study.quiz_start",
        ToolOutcome::Done,
        Some(awaits("Qui ?")),
    )
}

/// An exchange with no call, that answered `output`.
fn chat(output: &str) -> Turn {
    Turn {
        output: output.to_owned(),
        tool_calls: Vec::new(),
        tool_results: Vec::new(),
        ..asked()
    }
}

fn pending(history: Vec<Turn>, request: &str) -> Option<Pending> {
    let history: Vec<Arc<Turn>> = history.into_iter().map(Arc::new).collect();
    read(&history, request, &owners(STUDY))
}

#[test]
fn the_last_exchange_s_wait_is_read_and_a_notice_is_no_exchange() {
    let found = pending(vec![asked()], "Victor Hugo").expect("awaited");
    assert!(!found.reminded());
    assert_eq!(
        found.reminder(Lang::Fr),
        "Ce n'est pas pris en compte. La question reste : Qui ?"
    );
    let notice = Turn {
        input: UserInput::Notice {
            text: "Rappel.".to_owned(),
            plugin_id: Some(PluginId::new("jarvis.reminders")),
        },
        ..chat("Rappel.")
    };
    assert!(pending(vec![asked(), notice], "Victor Hugo").is_some());
    assert_eq!(pending(vec![asked(), chat("Il est midi.")], "Hugo"), None);
}

#[test]
fn a_reminder_prolongs_the_wait_once() {
    let said = "Il est midi.\nCe n'est pas pris en compte. La question reste : Qui ?";
    let found = pending(vec![asked(), chat(said)], "Hugo").expect("prolonged");
    assert!(found.reminded());
    let history = vec![asked(), chat(said), chat(said)];
    assert_eq!(pending(history, "Hugo"), None);
}

#[test]
fn a_request_that_says_stop_leaves() {
    for request in [
        "Stop.",
        "Arrête le quiz",
        "On peut arrêter ?",
        "stop the quiz",
    ] {
        assert_eq!(pending(vec![asked()], request), None, "{request}");
    }
}

#[test]
fn a_wait_declared_by_a_request_that_left_is_not_taken_up_again() {
    let score = Turn {
        input: UserInput::Text {
            text: "Arrête le quiz, j'ai combien ?".to_owned(),
            attachments: None,
        },
        ..asked()
    };
    assert_eq!(pending(vec![asked(), score], "Quelle heure ?"), None);
}

#[test]
fn a_turn_cut_before_it_did_anything_is_no_exchange() {
    let cut = Turn {
        status: TurnStatus::Interrupted,
        ..chat("")
    };
    assert!(pending(vec![asked(), cut.clone()], "Je crois.").is_some());
    let left = Turn {
        input: UserInput::Text {
            text: "Arrête le quiz".to_owned(),
            attachments: None,
        },
        ..cut
    };
    assert_eq!(pending(vec![asked(), left], "Quelle heure ?"), None);
    // Cut once it had only loaded a tool: nothing was done either.
    let loading = Turn {
        status: TurnStatus::Interrupted,
        output: String::new(),
        ..turn(STUDY, "tools.load", ToolOutcome::Done, None)
    };
    assert!(pending(vec![asked(), loading], "Je crois.").is_some());
}

#[test]
fn leaving_after_a_cut_turn_reaches_the_turn_that_asked() {
    let reminded = chat("Ce n'est pas pris en compte. La question reste : Qui ?");
    let cut = Turn {
        status: TurnStatus::Interrupted,
        ..chat("")
    };
    let mut session = OpenSession::new(ModelProfileId::new("p"), Timestamp::new(0));
    for turn in [asked(), reminded, cut] {
        session.push(turn, ModelProfileId::new("p"), Timestamp::new(0));
    }
    assert_eq!(session.forget_awaited(), [TurnId::new("t1")]);
}

#[test]
fn only_the_plugin_s_own_offered_tool_is_awaited() {
    let history: Vec<Arc<Turn>> = vec![Arc::new(asked())];
    // The plugin is off, its tool set to « Jamais », or another plugin's.
    assert_eq!(read(&history, "Hugo", &HashMap::new()), None);
    assert_eq!(read(&history, "Hugo", &owners("jarvis.other")), None);
    let connection = turn("mcp:x", "x.ask", ToolOutcome::Done, Some(awaits("?")));
    let history = vec![Arc::new(connection)];
    assert_eq!(read(&history, "Hugo", &owners("mcp:x")), None);
}

#[test]
fn a_failed_call_declares_nothing_and_an_answered_one_ends_the_wait() {
    let failed = turn(
        STUDY,
        "study.quiz_start",
        ToolOutcome::Failed,
        Some(awaits("?")),
    );
    assert_eq!(pending(vec![failed], "Hugo"), None);
    // The last question answered: the start's wait, in the same turn, is over.
    let mut both = asked();
    let answered = turn(STUDY, ANSWER, ToolOutcome::Done, None);
    both.tool_calls.push(ToolCall {
        id: ToolCallId::new("c2"),
        ..answered.tool_calls[0].clone()
    });
    both.tool_results.push(ToolResult {
        call_id: ToolCallId::new("c2"),
        ..answered.tool_results[0].clone()
    });
    assert_eq!(pending(vec![both], "Merci"), None);
}

#[test]
fn only_a_call_that_does_something_else_or_the_awaited_one_ends_the_wait() {
    let found = pending(vec![asked()], "Hugo").expect("awaited");
    let names = |tools: &[&str]| {
        tools
            .iter()
            .map(|&tool| tool.to_owned())
            .collect::<Vec<_>>()
    };
    assert!(found.ended_by(&names(&[ANSWER]), false));
    assert!(found.ended_by(&names(&["clock.now"]), true));
    assert!(!found.ended_by(&names(&["clock.now"]), false));
    assert!(!found.ended_by(&names(&["tools.load", "load_skill"]), true));
    assert!(!found.ended_by(&[], false));
}

#[test]
fn the_line_of_the_second_try_holds_the_tool_and_the_arguments_and_no_question() {
    let line = pending(vec![asked()], "Hugo")
        .expect("awaited")
        .second_try_line();
    assert!(line.contains(ANSWER), "{line}");
    assert!(line.contains(r#"{"quizId":"q1"}"#), "{line}");
    assert!(
        line.contains("If it does not answer it, call nothing"),
        "{line}"
    );
    assert!(!line.contains("Qui ?"), "{line}");
}
