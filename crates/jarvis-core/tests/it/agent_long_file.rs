//! A file too long for the request is read whole all the same, part by part,
//! and Jarvis says itself when it did not read the end (ADR-0179).

#![expect(
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::{attached, fakes};

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use attached::{NOTES, opening, said, with_files};
use fakes::{Answer, FakeTools, MockChatModel, agent, calls, returns, run, says, status, turn};
use futures::StreamExt as _;
use jarvis_core::AgentLoop;
use jarvis_protocol::{
    AnswerStream, ChatError, ChatMessage, ChatModel, ChatRequest, Engine as _, EngineEvent,
    FinishReason, ToolContent, TurnStatus, UserInput,
};
use serde_json::json;
use tokio_util::sync::CancellationToken;

const MOVED: &str = "La réunion de l'équipe est déplacée au jeudi 14 janvier à 15 h 30.";

/// A text of `lines` lines, about 70 bytes each, no two alike, with [`MOVED`]
/// in the middle.
fn minutes(lines: usize) -> String {
    (0..lines)
        .map(|n| {
            if n == lines / 2 {
                format!("{MOVED}\n")
            } else {
                format!("Point {n} : le groupe a relu le dossier et n'a rien à y ajouter.\n")
            }
        })
        .collect()
}

fn reader(text: &str) -> Arc<FakeTools> {
    FakeTools::new(&[("jarvis.files", "files.read", returns(text))])
}

/// The parts of the file the model was given, in order, without what comes
/// before each.
fn parts(model: &MockChatModel) -> Vec<String> {
    let part = |request: &ChatRequest| {
        let [ChatMessage::System(_), ChatMessage::User(parts)] = request.messages.as_slice() else {
            return None;
        };
        let [ToolContent::Text { text }] = parts.as_slice() else {
            return None;
        };
        let (_, part) = text.split_once(" of the file:\n")?;
        assert!(request.tools.is_empty(), "a part is read with no tool");
        Some(part.to_owned())
    };
    model.requests().iter().filter_map(part).collect()
}

/// The last tool result of the model's last request.
fn told(model: &MockChatModel) -> String {
    let last = model.requests().pop().expect("a request");
    let result = last
        .messages
        .into_iter()
        .rev()
        .find_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text),
            _ => None,
        });
    result.expect("a tool result")
}

/// What the model says of a part that holds nothing for the request.
const ABOUT: &str = "ABOUT: Des points divers de la réunion.";

/// `count` parts, [`MOVED`] in the middle one.
fn found_in(count: usize) -> Vec<Answer> {
    (0..count)
        .map(|n| {
            if n == count / 2 {
                says(&[ABOUT, "\n", MOVED])
            } else {
                says(&[ABOUT])
            }
        })
        .collect()
}

#[tokio::test]
async fn a_long_attached_file_is_read_to_its_end_before_the_answer() {
    // About 104 KB, as the file of the failed try.
    let text = minutes(1_500);
    let mut answers = found_in(5);
    answers.push(says(&["Au jeudi 14 janvier, à 15 h 30."]));
    let (model, tools) = (fakes::model(answers), reader(&text));
    let events = run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("la reunion est deplacer a quand ?", &[NOTES]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let parts = parts(&model);
    assert_eq!(parts.len(), 5);
    assert!(parts.concat() == text, "some of the file was not read");
    assert_eq!(tools.called(), ["files.read"]);
    let told = told(&model);
    assert!(told.contains(MOVED), "{told}");
    assert!(told.contains("whole file for you, 1500 lines"), "{told}");
    // Each part says what it is about, for « résume » beside something else;
    // told that the file was too long to be shown, the model said it had not
    // read it.
    assert_eq!(told.matches(ABOUT).count(), 5, "{told}");
    assert!(!told.contains("too long to be shown"), "{told}");
    let asked = fakes::text_of(&model.requests()[0].messages[0]);
    assert!(asked.contains("whatever the request:\nABOUT:"), "{asked}");
    // Nothing of the parts is said, and the step shows what the model read.
    assert_eq!(said(&events), "Au jeudi 14 janvier, à 15 h 30.");
    let shown = events.iter().find_map(|event| match event {
        EngineEvent::ToolResult { result, .. } => Some(result.content.clone()),
        _ => None,
    });
    assert_eq!(shown, Some(vec![ToolContent::Text { text: told }]));
    let progress: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            EngineEvent::ToolProgress {
                progress, total, ..
            } => Some((*progress, *total)),
            _ => None,
        })
        .collect();
    assert_eq!(progress.first(), Some(&(Some(1.0), Some(5.0))));
    assert_eq!(progress.last(), Some(&(Some(5.0), Some(5.0))));
}

#[tokio::test]
async fn a_file_the_model_reads_again_is_read_whole_for_what_was_asked_before() {
    // An argument left null asks for nothing less.
    let read = r#"{"path":"notes.txt","range":null}"#;
    let mut answers = vec![calls(&[("files.read", read)])];
    answers.extend(found_in(5));
    // The same call again gives the same, without reading the parts again.
    answers.push(calls(&[("files.read", r#"{"path":"notes.txt"}"#)]));
    answers.push(says(&["Oui : au jeudi 14 janvier."]));
    let (model, tools) = (fakes::model(answers), reader(&minutes(1_500)));
    let asked = UserInput::Text {
        attachments: None,
        text: "la reunion est deplacer a quand ?".to_owned(),
    };
    let context = fakes::context(
        "t'es sur ? regarde tout le fichier",
        vec![turn("t0", asked, "Aucune mention.")],
    );
    let events = run(&agent(&model, &tools, &Arc::new(opening())), context).await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(parts(&model).len(), 5);
    assert!(told(&model).contains(MOVED));
    assert!(told(&model).contains("whole file"));
    let ChatMessage::User(first) = &model.requests()[1].messages[1] else {
        panic!("the part");
    };
    let ToolContent::Text { text } = &first[0] else {
        panic!("a text");
    };
    assert!(
        text.contains("- la reunion est deplacer a quand ?"),
        "{}",
        &text[..300]
    );
    assert!(
        text.contains("request: t'es sur ? regarde tout le fichier"),
        "{}",
        &text[..300]
    );
}

#[tokio::test]
async fn jarvis_says_itself_that_it_did_not_read_the_end() {
    // About 700 KB: the turn reads 256 KiB of it.
    let text = minutes(10_000);
    let mut answers: Vec<_> = (0..11).map(|_| says(&[ABOUT])).collect();
    answers.push(says(&["Je n'ai rien trouvé dans le début."]));
    let (model, tools) = (fakes::model(answers), reader(&text));
    let events = run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("la reunion est deplacer a quand ?", &[NOTES]),
    )
    .await;

    let read = parts(&model).concat();
    assert_eq!(read.len(), text.floor_char_boundary(256 * 1024));
    assert!(text.starts_with(&read));
    let said = said(&events);
    assert!(said.starts_with("notes.txt est trop long"), "{said}");
    assert!(said.contains("je n'en lis que le début"), "{said}");
    let told = told(&model);
    assert!(told.contains("read its beginning only"), "{told}");
    assert!(!told.contains("whole file"), "{told}");
}

#[tokio::test]
async fn long_files_attached_together_share_the_room_of_the_request() {
    let long = "Une phrase recopiée. ".repeat(3_000);
    let mut answers: Vec<_> = (0..6).map(|_| says(&[&long])).collect();
    answers.push(says(&["Voilà."]));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns(&"é".repeat(30_000))),
        (
            "jarvis.docs",
            "docx.read_file",
            returns(&"à".repeat(30_000)),
        ),
    ]);
    let gate = fakes::FakeGate {
        opens: vec![("txt", "files.read"), ("docx", "docx.read_file")],
        ..fakes::FakeGate::default()
    };
    run(
        &agent(&model, &tools, &Arc::new(gate)),
        with_files("resume", &[NOTES, r"C:\Users\me\b.docx"]),
    )
    .await;
    let last = model.requests().pop().expect("a request");
    let results: Vec<_> = last
        .messages
        .iter()
        .filter_map(|message| match message {
            ChatMessage::Tool { text, .. } => Some(text.len()),
            _ => None,
        })
        .collect();
    assert_eq!(results.len(), 2);
    // Half of the 24,000 tokens, at 3 bytes each.
    assert!(results.iter().sum::<usize>() <= 36_000, "{results:?}");
    for message in &last.messages {
        assert!(!fakes::text_of(message).contains("truncated"));
    }
}

#[tokio::test]
async fn a_sentence_that_helps_wins_over_what_its_part_is_about() {
    // The room of the first of ten files, over the parts of 256 KiB, holds one
    // of the two only.
    let paths: Vec<_> = (0..10)
        .map(|n| format!(r"C:\Users\me\notes{n}.txt"))
        .collect();
    let paths: Vec<_> = paths.iter().map(String::as_str).collect();
    let about = format!("{ABOUT} {}", "Le groupe relit le dossier. ".repeat(8));
    let part = |n| match n {
        5 => says(&[&about, "\n", MOVED]),
        _ => says(&[&about]),
    };
    let mut answers: Vec<_> = (0..11).map(part).collect();
    answers.push(says(&["Au 14 janvier."]));
    let (model, tools) = (fakes::model(answers), reader(&minutes(3_700)));
    run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("la reunion est deplacer a quand ?", &paths),
    )
    .await;
    let last = model.requests().pop().expect("a request");
    let first = last.messages.iter().find_map(|message| match message {
        ChatMessage::Tool { text, .. } => Some(text.as_str()),
        _ => None,
    });
    let first = first.expect("a tool result");
    assert!(
        first.contains(&format!("[Part 6 of 11]\n{MOVED}\n")),
        "{first}"
    );
    // A part with nothing that helps still says what it is about.
    assert!(
        first.contains(&format!("[Part 2 of 11]\n{ABOUT}")),
        "{first}"
    );
}

#[tokio::test]
async fn a_part_the_model_did_not_finish_fails_the_turn_rather_than_give_nothing() {
    let mut answers = vec![Answer::Events(fakes::text(&["NOTH"]))];
    answers.extend(found_in(4));
    answers.push(says(&["Rien."]));
    let (model, tools) = (fakes::model(answers), reader(&minutes(1_500)));
    let events = run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("la reunion ?", &[NOTES]),
    )
    .await;
    assert_eq!(status(&events).0, TurnStatus::Failed);
}

#[tokio::test]
async fn a_file_that_fits_is_given_whole_whatever_is_attached_with_it() {
    // About 20 KB, more than its fifth of the room.
    let text = minutes(280);
    let model = fakes::model(vec![says(&["Voilà."])]);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns(&text)),
        (
            "jarvis.files",
            "files.look",
            fakes::Behavior::Returns(vec![attached::image("PIXELS")]),
        ),
    ]);
    let photos = [1, 2, 3, 4].map(|n| format!(r"C:\Users\me\{n}.png"));
    let mut paths = vec![NOTES];
    paths.extend(photos.iter().map(String::as_str));
    run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("resume", &paths),
    )
    .await;
    assert_eq!(model.requests().len(), 1, "read in parts");
    assert_eq!(told(&model), text);
}

#[tokio::test]
async fn a_part_is_read_with_the_users_last_requests_and_no_long_one() {
    let pasted = format!("{} lequel est le bon ?", "texte collé ".repeat(8_000));
    let notice = |id| {
        let input = UserInput::Notice {
            plugin_id: None,
            text: "Il est l'heure.".to_owned(),
        };
        turn(id, input, "")
    };
    let asked = UserInput::Text {
        attachments: None,
        text: pasted,
    };
    let mut context = with_files("regarde tout le fichier", &[NOTES]);
    let history = [turn("t0", asked, "Celui-ci."), notice("t1"), notice("t2")];
    context.history = history.into_iter().map(Arc::new).collect();
    let mut answers = found_in(5);
    answers.push(says(&["Voilà."]));
    let (model, tools) = (fakes::model(answers), reader(&minutes(1_500)));
    run(&agent(&model, &tools, &Arc::new(opening())), context).await;

    let requests = model.requests();
    let first = fakes::text_of(&requests[0].messages[1]);
    let (question, _) = first.split_once("Part 1 of 5").expect("a part");
    assert!(question.contains("lequel est le bon ?"), "{question}");
    assert!(!question.contains("Il est l'heure."), "{question}");
    assert!(question.len() < 2_000, "{}", question.len());
}

#[tokio::test]
async fn a_second_file_past_what_the_turn_reads_is_told_cut() {
    // 200 KB each: the second has 56 KB left, then nothing for a third.
    let mut answers: Vec<_> = (0..12).map(|_| says(&[ABOUT])).collect();
    answers.push(says(&["Voilà."]));
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns(&minutes(3_000))),
        (
            "jarvis.docs",
            "docx.read_file",
            returns(&"a".repeat(200_000)),
        ),
        (
            "jarvis.pdf",
            "study.read_course",
            returns(&"b".repeat(200_000)),
        ),
    ]);
    let model = fakes::model(answers);
    let gate = fakes::FakeGate {
        opens: vec![
            ("txt", "files.read"),
            ("docx", "docx.read_file"),
            ("pdf", "study.read_course"),
        ],
        ..fakes::FakeGate::default()
    };
    let paths = [NOTES, r"C:\Users\me\b.docx", r"C:\Users\me\c.pdf"];
    let events = run(
        &agent(&model, &tools, &Arc::new(gate)),
        with_files("la reunion ?", &paths),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(parts(&model).concat().len(), 256 * 1024);
    let said = said(&events);
    assert!(!said.contains("notes.txt est trop long"), "{said}");
    assert!(said.contains("b.docx est trop long"), "{said}");
    assert!(said.contains("c.pdf est trop long"), "{said}");
    let told = told(&model);
    assert!(told.contains("read only what follows, its beginning"));
    assert!(told.contains("bbb"));
}

#[tokio::test]
async fn a_stop_ends_the_reading_of_a_part() {
    let (model, tools) = (
        fakes::model(vec![Answer::Hang(fakes::text(&["Au"]))]),
        reader(&minutes(1_500)),
    );
    let cancel = CancellationToken::new();
    let engine = agent(&model, &tools, &Arc::new(opening()));
    let mut events = engine.run_turn(with_files("la reunion ?", &[NOTES]), cancel.clone());
    let mut last = None;
    while let Some(event) = events.next().await {
        if matches!(event, EngineEvent::ToolProgress { .. }) {
            cancel.cancel();
        }
        last = Some(event);
    }
    assert!(
        matches!(
            last,
            Some(EngineEvent::Done {
                status: TurnStatus::Interrupted,
                ..
            })
        ),
        "{last:?}"
    );
    assert_eq!(model.requests().len(), 1);
}

#[tokio::test]
async fn a_sheet_read_in_parts_is_never_told_as_the_whole_file() {
    let book = r"C:\Users\me\b.xlsx";
    let arguments = json!({ "path": book, "sheet": "Janvier" }).to_string();
    let mut answers = vec![calls(&[("xlsx.read_file", &arguments)])];
    answers.extend((0..5).map(|_| says(&[ABOUT])));
    answers.push(says(&["Rien dans la feuille de janvier."]));
    let rows = returns(&minutes(1_500));
    let tools = FakeTools::new(&[("jarvis.office", "xlsx.read_file", rows)]);
    let gate = fakes::FakeGate {
        opens: vec![("xlsx", "xlsx.read_file")],
        ..fakes::FakeGate::default()
    };
    let model = fakes::model(answers);
    let context = fakes::context("la reunion est deplacer a quand ?", Vec::new());
    run(&agent(&model, &tools, &Arc::new(gate)), context).await;

    let told = told(&model);
    assert!(told.contains("all that this call asked for"), "{told}");
    assert!(!told.contains("whole file"), "{told}");
}

#[tokio::test]
async fn two_long_files_read_again_in_the_turn_cost_nothing_more() {
    let both: Vec<_> = [NOTES, r"C:\Users\me\b.docx"]
        .map(|path| json!({ "path": path }).to_string())
        .into();
    let again = [
        ("files.read", both[0].as_str()),
        ("docx.read_file", both[1].as_str()),
    ];
    let mut answers = found_in(5);
    answers.extend(found_in(5));
    answers.extend([calls(&again), says(&["Voilà."])]);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns(&minutes(1_500))),
        ("jarvis.docs", "docx.read_file", returns(&minutes(1_490))),
    ]);
    let gate = fakes::FakeGate {
        opens: vec![("txt", "files.read"), ("docx", "docx.read_file")],
        ..fakes::FakeGate::default()
    };
    let model = fakes::model(answers);
    let events = run(
        &agent(&model, &tools, &Arc::new(gate)),
        with_files("resume", &[NOTES, r"C:\Users\me\b.docx"]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    assert_eq!(tools.called().len(), 4);
    assert_eq!(parts(&model).len(), 10);
}

#[tokio::test]
async fn a_read_the_gate_refuses_takes_no_share_of_the_room() {
    // About 34 KB: it fits alone, not with room kept for another file.
    let text = minutes(520);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns(&text)),
        ("jarvis.docs", "docx.read_file", returns("Refusé.")),
    ]);
    let gate = fakes::FakeGate {
        opens: vec![("txt", "files.read"), ("docx", "docx.read_file")],
        refuse: vec!["docx.read_file".to_owned()],
        ..fakes::FakeGate::default()
    };
    let model = fakes::model(vec![says(&["Voilà."])]);
    run(
        &agent(&model, &tools, &Arc::new(gate)),
        with_files("resume", &[NOTES, r"C:\Users\me\b.docx"]),
    )
    .await;
    assert_eq!(tools.called(), ["files.read"]);
    let requests = model.requests();
    assert_eq!(requests.len(), 1, "read in parts");
    assert!(text.len() > 32_000 && text.len() < 36_000, "{}", text.len());
}

/// A model whose every request takes [`PART_TIME`] before `answers` gives it.
struct SlowModel(Arc<MockChatModel>);

const PART_TIME: Duration = Duration::from_millis(100);

#[async_trait]
impl ChatModel for SlowModel {
    async fn chat(&self, request: &ChatRequest) -> Result<Box<dyn AnswerStream>, ChatError> {
        tokio::time::sleep(PART_TIME).await;
        self.0.chat(request).await
    }
}

/// The reads of a plan run side by side (ADR-0168): their parts do not, and
/// each file's wait and progress come before its own result.
#[tokio::test(start_paused = true)]
async fn long_files_opened_side_by_side_are_read_one_after_the_other() {
    let mut answers = found_in(5);
    answers.extend(found_in(5));
    answers.push(says(&["Voilà."]));
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns(&minutes(1_500))),
        ("jarvis.docs", "docx.read_file", returns(&minutes(1_490))),
    ]);
    let both = vec!["files.read".to_owned(), "docx.read_file".to_owned()];
    let gate = Arc::new(fakes::FakeGate {
        opens: vec![("txt", "files.read"), ("docx", "docx.read_file")],
        reads: both.clone(),
        ..fakes::FakeGate::default()
    });
    let model = Arc::new(SlowModel(fakes::model(answers)));
    let engine = AgentLoop::new(model, tools, gate);
    let events = run(
        &engine,
        with_files("resume", &[NOTES, r"C:\Users\me\b.docx"]),
    )
    .await;

    assert_eq!(status(&events).0, TurnStatus::Done);
    let mut tool_of = HashMap::new();
    let mut seen = Vec::new();
    for event in &events {
        let (what, id) = match event {
            EngineEvent::ToolUse(call) => {
                tool_of.insert(call.id.clone(), call.tool.clone());
                ("starts", &call.id)
            }
            EngineEvent::ToolSlow { call_id, .. } => ("is long", call_id),
            EngineEvent::ToolProgress { call_id, .. } => ("goes on", call_id),
            EngineEvent::ToolResult { result, duration } => {
                // The step lasts as long as its parts, and no longer.
                assert_eq!(*duration, Some(PART_TIME * 5));
                ("ends", &result.call_id)
            }
            _ => continue,
        };
        seen.push((what, tool_of[id].clone()));
    }
    seen.dedup();
    let [first, second] = &both[..] else {
        panic!("two tools");
    };
    let expected = [
        ("starts", first),
        ("starts", second),
        ("is long", first),
        ("goes on", first),
        ("ends", first),
        ("is long", second),
        ("goes on", second),
        ("ends", second),
    ]
    .map(|(what, tool)| (what, tool.clone()));
    assert_eq!(seen, expected);
}

#[tokio::test]
async fn a_part_whose_answer_was_cut_does_not_give_its_last_line() {
    // The cut line starts as one of the part does, so it would pass for a copy.
    let cut = &MOVED[..MOVED.floor_char_boundary(MOVED.len() - 12)];
    let mut events = fakes::text(&[ABOUT, "\n", cut]);
    events.push(fakes::finished(FinishReason::Length, Vec::new()));
    let mut answers = found_in(2);
    answers.push(Answer::Events(events));
    answers.extend(found_in(1).into_iter().chain([says(&[ABOUT])]));
    answers.push(says(&["Voilà."]));
    let (model, tools) = (fakes::model(answers), reader(&minutes(1_500)));
    run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("la reunion ?", &[NOTES]),
    )
    .await;
    let told = told(&model);
    let (_, part) = told.split_once("[Part 3 of 5]\n").expect("the part");
    let (part, _) = part.split_once("\n[Part 4").expect("the next");
    assert_eq!(part, format!("{ABOUT} […]"));
}

#[tokio::test]
async fn a_part_past_the_context_never_blames_the_request() {
    let full = ChatError::ContextFull("too many tokens".to_owned());
    let (model, tools) = (
        fakes::model(vec![Answer::Fail(full)]),
        reader(&minutes(1_500)),
    );
    let events = run(
        &agent(&model, &tools, &Arc::new(opening())),
        with_files("la reunion ?", &[NOTES]),
    )
    .await;
    assert_eq!(status(&events).0, TurnStatus::Failed);
    assert_eq!(said(&events), "");
}
