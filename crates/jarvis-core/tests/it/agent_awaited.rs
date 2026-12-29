//! While a plugin waits for the user's answer, what the model says of it is
//! not taken without the call to the awaited tool, and the user is never held
//! there (JAR-478, ADR-0155).

use crate::support::{attached, fakes};

use std::sync::Arc;

use attached::{NOTES, opening, with_files};
use fakes::{
    Answer, Behavior, FakeGate, FakeTools, agent, calls, context, returns, run, says, text_of,
    tool_names, turn,
};
use jarvis_protocol::{
    Awaits, ChatMessage, EngineEvent, PluginId, ToolCall, ToolCallId, ToolOutcome, ToolResult,
    Turn, UserInput,
};
use serde_json::json;

const STUDY: &str = "jarvis.study";
const START: &str = "study.quiz_start";
const ANSWER: &str = "study.quiz_answer";
const QUESTION: &str = "En quelle année a eu lieu la prise de la Bastille ?";
const REMINDER: &str = "Ce n'est pas pris en compte. La question reste : En quelle année a eu lieu \
     la prise de la Bastille ?";
/// What only the second try's message holds.
const SECOND_TRY: &str = "If it does not answer it, call nothing";

fn awaits() -> Awaits {
    Awaits {
        tool: ANSWER.to_owned(),
        arguments: json!({ "quizId": "histoire-1" }),
        question: Some(QUESTION.to_owned()),
    }
}

/// The turn that asked the question.
fn asked() -> Turn {
    let mut asked = turn(
        "t1",
        UserInput::Text {
            text: "Interroge-moi.".to_owned(),
            attachments: None,
        },
        QUESTION,
    );
    asked.tool_calls.push(ToolCall {
        id: ToolCallId::new("c1"),
        plugin_id: PluginId::new(STUDY),
        tool: START.to_owned(),
        arguments: json!({}),
        decision: None,
        summary: None,
        label: None,
    });
    asked.tool_results.push(ToolResult {
        call_id: ToolCallId::new("c1"),
        content: Vec::new(),
        outcome: ToolOutcome::Done,
        undo: None,
        awaits: Some(awaits()),
        receipt: None,
        answer: None,
        names: None,
    });
    asked
}

fn study() -> Arc<FakeTools> {
    FakeTools::new(&[
        (STUDY, START, returns("started")),
        (STUDY, ANSWER, returns("Wrong. Say it.")),
        ("jarvis.clock", "clock.now", returns("12:00")),
    ])
}

/// What a turn said, and the requests the model read, after `history`.
async fn heard(
    history: Vec<Turn>,
    request: &str,
    answers: Vec<Answer>,
    tools: &Arc<FakeTools>,
    gate: FakeGate,
) -> (String, Vec<Vec<ChatMessage>>) {
    let model = fakes::model(answers);
    let gate = Arc::new(gate);
    let events = run(&agent(&model, tools, &gate), context(request, history)).await;
    let said = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let requests = model.requests().into_iter().map(|sent| sent.messages);
    (said, requests.collect())
}

fn second_tries(requests: &[Vec<ChatMessage>]) -> Vec<usize> {
    requests
        .iter()
        .enumerate()
        .filter(|(_, messages)| {
            messages
                .iter()
                .any(|message| text_of(message).contains(SECOND_TRY))
        })
        .map(|(index, _)| index)
        .collect()
}

#[tokio::test]
async fn a_verdict_without_the_call_is_never_said_and_the_second_try_calls_the_tool() {
    let tools = study();
    let answers = vec![
        says(&[
            "C'est correct ! ",
            "La prise de la Bastille a eu lieu en 1789.",
        ]),
        calls(&[(ANSWER, r#"{"quizId":"histoire-1","correct":false}"#)]),
        says(&["Pas tout à fait."]),
    ];
    let (said, requests) =
        heard(vec![asked()], "1792.", answers, &tools, FakeGate::default()).await;

    assert_eq!(said, "Pas tout à fait.");
    assert_eq!(tools.called(), [ANSWER]);
    assert_eq!(second_tries(&requests), [1], "read by the second try alone");
    let line = text_of(requests[1].last().expect("a message"));
    assert!(line.contains(ANSWER), "{line}");
    assert!(line.contains(r#"{"quizId":"histoire-1"}"#), "{line}");
    assert!(!line.contains("Bastille"), "no text of the course: {line}");
}

/// A change of subject is never counted as a wrong answer.
#[tokio::test]
async fn a_change_of_subject_counts_nothing_and_says_the_question_again() {
    let tools = study();
    let answers = vec![says(&["Il est midi."]), says(&["Il est midi."])];
    let (said, requests) = heard(
        vec![asked()],
        "Quelle heure est-il ?",
        answers,
        &tools,
        FakeGate::default(),
    )
    .await;

    assert_eq!(said, format!("Il est midi.\n{REMINDER}"));
    assert_eq!(requests.len(), 2);
    assert!(tools.called().is_empty(), "{:?}", tools.called());
}

#[tokio::test]
async fn the_question_is_not_said_again_twice_in_a_row() {
    let reminded = turn(
        "t2",
        UserInput::Text {
            text: "Quelle heure est-il ?".to_owned(),
            attachments: None,
        },
        &format!("Il est midi.\n{REMINDER}"),
    );
    for (answer, shown) in [
        ("Il est midi.", "Il est midi."),
        (
            "C'est noté.",
            "C'est noté.\nEn fait, rien n'a été fait pour l'instant.",
        ),
    ] {
        let history = vec![asked(), reminded.clone()];
        let answers = vec![says(&[answer]), says(&[answer])];
        let (said, requests) = heard(
            history,
            "Autre chose.",
            answers,
            &study(),
            FakeGate::default(),
        )
        .await;
        assert_eq!((said.as_str(), requests.len()), (shown, 2), "{answer}");
    }
}

#[tokio::test]
async fn a_claimed_action_at_the_second_try_leaves_the_question_alone() {
    let answers = vec![says(&["C'est noté."]), says(&["C'est noté."])];
    let (said, _) = heard(
        vec![asked()],
        "1789.",
        answers,
        &study(),
        FakeGate::default(),
    )
    .await;
    assert_eq!(said, REMINDER);
}

/// « Arrête le quiz » reaches the model, and is answered at once.
#[tokio::test]
async fn a_request_that_says_stop_is_not_held() {
    for request in ["Arrête le quiz.", "stop"] {
        let answers = vec![says(&["Entendu."])];
        let (said, requests) = heard(
            vec![asked()],
            request,
            answers,
            &study(),
            FakeGate::default(),
        )
        .await;
        assert_eq!(said, "Entendu.", "{request}");
        assert_eq!(requests.len(), 1, "{request}");
    }
}

#[tokio::test]
async fn a_refused_call_to_the_awaited_tool_ends_the_wait() {
    let gate = FakeGate {
        refuse: vec![ANSWER.to_owned()],
        ..FakeGate::default()
    };
    let answers = vec![
        says(&["Juste."]),
        calls(&[(ANSWER, r#"{"quizId":"histoire-1","correct":true}"#)]),
    ];
    let (said, requests) = heard(vec![asked()], "1789.", answers, &study(), gate).await;
    assert_eq!(said, "D'accord, je ne le fais pas.");
    assert_eq!(requests.len(), 2);
}

#[tokio::test]
async fn a_non_to_another_tool_keeps_the_awaited_question() {
    let gate = FakeGate {
        refuse: vec!["clock.now".to_owned()],
        ..FakeGate::default()
    };
    let answers = vec![calls(&[("clock.now", "{}")])];
    let (said, requests) = heard(
        vec![asked()],
        "Quelle heure est-il ?",
        answers,
        &study(),
        gate,
    )
    .await;
    assert_eq!(said, format!("D'accord, je ne le fais pas.\n{REMINDER}"));
    assert_eq!(requests.len(), 1);
}

#[tokio::test]
async fn a_plugin_turned_off_since_the_question_holds_nothing() {
    let tools = FakeTools::new(&[("jarvis.clock", "clock.now", returns("12:00"))]);
    let answers = vec![says(&["C'est correct."])];
    let (said, requests) =
        heard(vec![asked()], "1789.", answers, &tools, FakeGate::default()).await;
    assert_eq!((said.as_str(), requests.len()), ("C'est correct.", 1));
}

/// A failed call declares nothing: the next turn is free.
#[tokio::test]
async fn a_failed_awaited_tool_ends_the_wait() {
    let tools = FakeTools::new(&[(STUDY, ANSWER, Behavior::Fails("unknown quiz".to_owned()))]);
    let answers = vec![
        calls(&[(ANSWER, r#"{"quizId":"histoire-1","correct":true}"#)]),
        says(&["Le quiz n'existe plus."]),
    ];
    let (said, requests) =
        heard(vec![asked()], "1789.", answers, &tools, FakeGate::default()).await;
    assert_eq!(said, "Le quiz n'existe plus.");
    assert_eq!(second_tries(&requests), [] as [usize; 0]);
}

#[tokio::test]
async fn another_tool_that_ran_leaves_no_second_try() {
    let tools = study();
    let answers = vec![calls(&[("clock.now", "{}")]), says(&["Il est midi."])];
    let (said, requests) = heard(
        vec![asked()],
        "Quelle heure est-il ?",
        answers,
        &tools,
        FakeGate::default(),
    )
    .await;
    assert_eq!((said.as_str(), requests.len()), ("Il est midi.", 2));
    assert_eq!(second_tries(&requests), [] as [usize; 0]);
}

/// A file the core opened is a tool that ran: the summary is said at once. One
/// the user refused to open leaves the wait as it was.
#[tokio::test]
async fn a_file_sent_during_the_wait_ends_it_once_it_is_opened() {
    let tools = FakeTools::new(&[
        (STUDY, ANSWER, returns("Right.")),
        ("jarvis.files", "files.read", returns("Le cours.")),
    ]);
    let refusing = FakeGate {
        refuse: vec!["files.read".to_owned()],
        ..opening()
    };
    let again = format!("Voilà.\n{REMINDER}");
    for (gate, expected, asked_for) in [(opening(), "Voilà.", 1), (refusing, again.as_str(), 2)] {
        let model = fakes::model(vec![says(&["Voilà."]), says(&["Voilà."])]);
        let mut context = with_files("Et ce cours ?", &[NOTES]);
        context.history = vec![Arc::new(asked())];
        let events = run(&agent(&model, &tools, &Arc::new(gate)), context).await;
        assert_eq!(attached::said(&events), expected);
        assert_eq!(model.requests().len(), asked_for);
    }
}

/// The quiz of an attached course: told to open the course again, the model
/// would end the wait and leave the answer uncounted.
#[tokio::test]
async fn an_answer_to_a_quiz_is_not_told_to_open_the_course_again() {
    let mut course = asked();
    course.input = with_files("Interroge-moi.", &[NOTES]).turn.input;
    course.tool_calls[0].tool = "files.read".to_owned();
    course.tool_calls[0].arguments = json!({ "path": NOTES });
    let mut quiz = course.clone();
    quiz.tool_results[0].awaits = None;
    for (history, told) in [(course, false), (quiz, true)] {
        let answers = vec![says(&["Juste."]), says(&["Juste."])];
        let (_, requests) = heard(vec![history], "1789.", answers, &study(), opening()).await;
        let note = format!("{:?}", requests[0]).contains("files opened earlier");
        assert_eq!(note, told);
    }
}

/// An awaited tool left out of the request (`tools.load`): a call loads it,
/// runs nothing, and the wait holds until it is proposed.
#[tokio::test]
async fn an_awaited_tool_not_loaded_yet_is_loaded_then_called() {
    let tools = study();
    // Past the tools' share of the context: the plugin's tools wait.
    for (tool, _) in tools.tools.lock().iter_mut() {
        if tool.spec.name == START {
            tool.spec.description = "x".repeat(30_000);
        }
    }
    let answer = r#"{"quizId":"histoire-1","correct":true}"#;
    let script = vec![
        calls(&[(ANSWER, answer)]),
        says(&["Juste."]),
        calls(&[(ANSWER, answer)]),
        says(&["Juste."]),
    ];
    let model = fakes::model(script);
    let gate = FakeGate::allowing();
    let mut context = context("1789.", vec![asked()]);
    context.profile.ctx_size = 8_192;
    let events = run(&agent(&model, &tools, &gate), context).await;

    let requests = model.requests();
    assert!(!tool_names(&requests[0]).contains(&ANSWER), "deferred");
    assert_eq!(tools.called(), [ANSWER]);
    assert_eq!(
        requests.len(),
        4,
        "the verdict said without the call is asked again"
    );
    let said: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::TextDelta(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["Juste."]);
}

/// A repetition ends the turn with the awaited tool not called.
#[tokio::test]
async fn a_repetition_while_a_tool_is_awaited_says_the_question_again() {
    let tools = FakeTools::new(&[
        (STUDY, START, returns("started")),
        (STUDY, ANSWER, returns("Wrong. Say it.")),
        ("mcp:gmail", "create_draft", returns("saved")),
    ]);
    // An address nobody gave: set aside each time, so nothing ends the wait.
    let draft = || calls(&[("create_draft", r#"{"to":["test@example.com"]}"#)]);
    let answers = vec![draft(), draft(), draft(), says(&["Il est midi."])];
    let (said, requests) = heard(
        vec![asked()],
        "Quelle heure est-il ?",
        answers,
        &tools,
        FakeGate::default(),
    )
    .await;

    assert_eq!(said, format!("Il est midi.\n{REMINDER}"));
    assert_eq!(requests.len(), 4);
}
