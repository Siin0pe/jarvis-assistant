//! The lines of a long file a request names by their place are given as they
//! are, and Jarvis says itself how many it takes (ADR-0179).

use crate::support::{attached, fakes, long_file};

use std::sync::Arc;
use std::time::Duration;

use attached::{NOTES, opening, opens, said, with_files};
use fakes::{Answer, FakeTools, MockChatModel, agent, calls, returns, run, says, status};
use futures::StreamExt as _;
use jarvis_protocol::{
    ChatError, ChatMessage, ChatRequest, Engine as _, EngineEvent, Sampling, ToolContent,
    TurnStatus,
};
use long_file::{ABOUT, MOVED, found_in, minutes, parts, reader, told};
use tokio_util::sync::CancellationToken;

/// A model that calls the tool on [`NOTES`], then gives `answers`.
fn after_reading(answers: Vec<Answer>) -> Arc<MockChatModel> {
    fakes::model([vec![opens(&[("files.read", NOTES)])], answers].concat())
}

/// « garde les 50 premières lignes »: given notes and a few lines, the model
/// filled what it lacked with the notes and called them the fifty.
#[tokio::test]
async fn the_lines_a_request_names_are_given_as_they_are_with_no_note() {
    let text = minutes(1_500);
    for (named, lines) in [
        ("FIRST 50", 0..50),
        ("LAST 10", 1_490..1_500),
        ("LINES 700 760", 699..760),
    ] {
        let model = after_reading(vec![says(&[named]), says(&["LINES"]), says(&["Voilà."])]);
        let request = with_files("garde les lignes 700 à 760", &[NOTES]);
        let events = run(
            &agent(&model, &reader(&text), &Arc::new(opening())),
            request,
        )
        .await;

        let (from, to) = (lines.start + 1, lines.end);
        let told = told(&model);
        let (note, given) = told.split_once("]\n").expect("the note");
        assert!(
            note.starts_with(&format!("[Lines {from} to {to} of 1500, as they are")),
            "{note}"
        );
        let expected: String = text.split_inclusive('\n').take(to).skip(from - 1).collect();
        assert_eq!(given, expected);
        // Nothing is read in parts, so nothing says that the file is.
        assert_eq!(parts(&model).len(), 0);
        assert_eq!(said(&events), "Voilà.");
        let waits = |event: &EngineEvent| matches!(event, EngineEvent::ToolSlow { .. });
        assert!(!events.iter().any(waits));
        // The same request always names the same lines.
        let requests = model.requests();
        let certain = |asked: &ChatRequest| asked.sampling == Sampling::MostLikely;
        assert!(requests[1..3].iter().all(certain));
        let ChatMessage::User(asked) = &requests[1].messages[1] else {
            panic!("the request");
        };
        let ToolContent::Text { text: asked } = &asked[0] else {
            panic!("a text");
        };
        assert_eq!(asked, "The user's request: garde les lignes 700 à 760");
    }
}

#[tokio::test]
async fn a_request_that_asks_more_than_lines_has_the_file_read_too() {
    // Anything but « LINES » does, not « FILE » alone.
    let mut answers = vec![says(&["FIRST 3"]), says(&["FILE."])];
    answers.extend(found_in(5));
    answers.push(says(&["Voilà."]));
    let (text, model) = (minutes(1_500), after_reading(answers));
    run(
        &agent(&model, &reader(&text), &Arc::new(opening())),
        with_files(
            "resume ce fichier et donne les 3 premieres lignes",
            &[NOTES],
        ),
    )
    .await;

    let told = told(&model);
    let first: String = text.split_inclusive('\n').take(3).collect();
    let whole = "[Jarvis read this whole file for you, 1500 lines";
    assert!(told.starts_with(whole), "{told}");
    // After the notes, or the model forgets the rest of the request.
    assert!(told.ends_with(&["]\n", &first].concat()), "{told}");
    assert!(told.contains(MOVED), "{told}");
}

#[tokio::test]
async fn jarvis_says_itself_that_it_gives_fewer_lines_than_asked() {
    let text = minutes(1_500);
    let model = after_reading(vec![
        says(&["LAST 1000"]),
        says(&["LINES"]),
        says(&["Voilà."]),
    ]);
    let events = run(
        &agent(&model, &reader(&text), &Arc::new(opening())),
        with_files("garde les 1000 dernières lignes", &[NOTES]),
    )
    .await;

    let told = told(&model);
    let (_, given) = told.split_once("]\n").expect("the note");
    let count = given.lines().count();
    assert!(count > 400 && count < 1_000, "{count}");
    assert!(text.ends_with(given), "not the last ones");
    let said = said(&events);
    let expected = format!("je n'en prends que {count}.");
    assert!(said.contains(&expected), "{said}");
    assert!(
        said.starts_with("notes.txt : tu demandes 1000 lignes"),
        "{said}"
    );
}

/// A sheet gives a cell a line, a slide a shape: « les 50 premières lignes »
/// would be cells or shapes.
#[tokio::test]
async fn cells_and_shapes_are_never_given_as_lines() {
    for (file, extension, tool) in [
        (r"C:\Users\me\b.xlsx", "xlsx", "xlsx.read_file"),
        (r"C:\Users\me\b.xlsm", "xlsm", "xlsx.read_file"),
        (r"C:\Users\me\b.pptx", "pptx", "pptx.read_file"),
        (r"C:\Users\me\b.pptm", "pptm", "pptx.read_file"),
        (r"C:\Users\me\b.ppsx", "ppsx", "pptx.read_file"),
    ] {
        let mut answers = found_in(5);
        answers.push(says(&["Voilà."]));
        let model = fakes::model([vec![opens(&[(tool, file)])], answers].concat());
        read_with(&model, &minutes(1_500), (file, extension, tool)).await;

        // The parts and the answer: which lines it names is not asked.
        assert_eq!(model.requests().len(), 7, "{file}");
        assert_eq!(parts(&model).len(), 5, "{file}");
        assert!(told(&model).starts_with("[Jarvis read this whole file"));
    }
}

/// « 1 200 » is one number or two, in the request or in the model's answer: the
/// file is read whole rather than 200 lines called all those asked for.
#[tokio::test]
async fn a_number_read_two_ways_gives_no_line() {
    for (request, answer) in [
        ("garde les 1 200 premières lignes", None),
        ("donne les lignes 100 150", None),
        ("garde les 1200 premières lignes", Some("FIRST 1 200")),
        ("garde les mille deux cents premières", Some("LINES 1 200")),
    ] {
        let mut answers: Vec<_> = answer.iter().map(|&answer| says(&[answer])).collect();
        answers.extend(found_in(5));
        answers.push(says(&["Voilà."]));
        let model = after_reading(answers);
        let request = with_files(request, &[NOTES]);
        run(
            &agent(&model, &reader(&minutes(1_500)), &Arc::new(opening())),
            request,
        )
        .await;
        // Which lines is not even asked of a request that reads two ways.
        let certain = |asked: &&ChatRequest| asked.sampling == Sampling::MostLikely;
        let asked = model.requests().iter().filter(certain).count();
        assert_eq!(asked, usize::from(answer.is_some()));
        assert_eq!(parts(&model).len(), 5);
        let told = told(&model);
        assert!(told.starts_with("[Jarvis read this whole file"), "{told}");
        assert!(!told.contains("names lines"), "{told}");
    }
}

/// `text`, that `tool` reads at `file`, asked for its lines.
async fn read_with(
    model: &Arc<MockChatModel>,
    text: &str,
    (file, extension, tool): (&str, &'static str, &'static str),
) -> Vec<EngineEvent> {
    let tools = FakeTools::new(&[("jarvis.other", tool, returns(text))]);
    let gate = fakes::FakeGate {
        opens: vec![(extension, tool)],
        ..fakes::FakeGate::default()
    };
    let request = with_files("donne ces lignes", &[file]);
    run(&agent(model, &tools, &Arc::new(gate)), request).await
}

/// The tool gives 256 KiB of a PDF at most, and says so in its last line.
#[tokio::test]
async fn the_last_lines_of_a_pdf_that_lacks_its_end_are_not_given() {
    let pdf = (r"C:\Users\me\b.pdf", "pdf", "study.read_course");
    let text = minutes(4_000);
    assert!(text.len() > 256 * 1024);
    for named in ["LAST 10", "LINES 3990 4100"] {
        let mut answers = vec![says(&[named]), says(&["LINES"])];
        answers.extend(found_in(11));
        answers.push(says(&["Voilà."]));
        let open = opens(&[(pdf.2, pdf.0)]);
        let model = fakes::model([vec![open], answers].concat());
        let events = read_with(&model, &text, pdf).await;
        assert!(told(&model).contains("read its beginning only"), "{named}");
        assert!(said(&events).starts_with("b.pdf"), "{}", said(&events));
    }
    let model = fakes::model(vec![
        opens(&[(pdf.2, pdf.0)]),
        says(&["FIRST 3"]),
        says(&["LINES"]),
        says(&["Voilà."]),
    ]);
    read_with(&model, &text, pdf).await;
    assert!(told(&model).starts_with("[Lines 1 to 3 of at least 4000, as"));
}

/// The model says once a turn whether the lines are all it needs, whatever the
/// file: the other one is read all the same.
#[tokio::test]
async fn beside_another_file_the_lines_never_stand_for_the_whole_of_one() {
    let other = r"C:\Users\me\b.docx";
    let mut answers = vec![says(&["FIRST 3"]), says(&["LINES"])];
    answers.extend((0..10).map(|_| says(&[ABOUT])));
    answers.push(says(&["Voilà."]));
    let both = [("files.read", NOTES), ("docx.read_file", other)];
    let model = fakes::model([vec![opens(&both)], answers].concat());
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns(&minutes(1_500))),
        ("jarvis.docs", "docx.read_file", returns(&minutes(1_501))),
    ]);
    let gate = fakes::FakeGate {
        opens: vec![("txt", "files.read"), ("docx", "docx.read_file")],
        ..fakes::FakeGate::default()
    };
    let request = "donne les 3 premieres lignes des notes et resume l'autre";
    let request = with_files(request, &[NOTES, other]);
    run(&agent(&model, &tools, &Arc::new(gate)), request).await;

    assert_eq!(parts(&model).len(), 10);
    let told = told(&model);
    assert!(told.contains("whole file for you, 1501 lines"), "{told}");
}

/// `first` attached, then b.docx, long, opened by the model in a plan of its
/// own, with `asked` for the short questions.
async fn then_opens_a_long_one(first: (&str, fakes::Behavior), asked: [Vec<Answer>; 2]) -> Turn {
    let (path, content) = first;
    let docx = r#"{"path":"C:\\Users\\me\\b.docx"}"#;
    let [before, after] = asked;
    let open = vec![calls(&[("docx.read_file", docx)])];
    let attached = vec![opens(&[("files.read", path)])];
    let last = vec![says(&["Voilà."])];
    let model = fakes::model([attached, before, open, after, found_in(5), last].concat());
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", content),
        ("jarvis.docs", "docx.read_file", returns(&minutes(1_501))),
    ]);
    let gate = fakes::FakeGate {
        opens: vec![
            ("txt", "files.read"),
            ("png", "files.read"),
            ("docx", "docx.read_file"),
        ],
        ..fakes::FakeGate::default()
    };
    let request = with_files("donne les 3 premieres lignes, et resume b.docx", &[path]);
    run(&agent(&model, &tools, &Arc::new(gate)), request).await;
    Turn {
        parts: parts(&model).len(),
        told: told(&model),
    }
}

/// What the model was given in a turn.
struct Turn {
    parts: usize,
    told: String,
}

fn which_lines() -> Vec<Answer> {
    vec![says(&["FIRST 3"]), says(&["LINES"])]
}

/// The same, for a file the model opens after another: a long one, whose lines
/// were given alone, a short one or an image, given as they are.
#[tokio::test]
async fn a_file_opened_after_any_other_is_read_too() {
    let photo = r"C:\Users\me\a.png";
    let image = fakes::Behavior::Returns(vec![attached::image("PIXELS")]);
    for (first, asked) in [
        ((NOTES, returns(&minutes(1_500))), [which_lines(), vec![]]),
        ((NOTES, returns("un\ndeux\n")), [vec![], which_lines()]),
        ((photo, image), [vec![], which_lines()]),
    ] {
        let path = first.0;
        let turn = then_opens_a_long_one(first, asked).await;
        assert_eq!(turn.parts, 5, "{path}");
        let whole = "[Jarvis read this whole file for you, 1501 lines";
        assert!(turn.told.starts_with(whole), "{}", turn.told);
    }
}

/// a.txt and b.docx in one plan, then b.docx once more, by a tool that gives
/// another text.
#[tokio::test]
async fn a_file_opened_again_is_still_beside_the_other() {
    let docx = r#"{"path":"C:\\Users\\me\\b.docx"}"#;
    let both = [
        ("files.read", NOTES),
        ("docx.read_file", r"C:\Users\me\b.docx"),
    ];
    let mut answers = vec![opens(&both), calls(&[("study.read_course", docx)])];
    answers.extend(which_lines());
    answers.extend(found_in(5));
    answers.push(says(&["Voilà."]));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns("un\ndeux\n")),
        ("jarvis.docs", "docx.read_file", returns("trois\n")),
        (
            "jarvis.study",
            "study.read_course",
            returns(&minutes(1_500)),
        ),
    ]);
    let gate = fakes::FakeGate {
        opens: vec![
            ("txt", "files.read"),
            ("docx", "docx.read_file"),
            ("pdf", "study.read_course"),
        ],
        ..fakes::FakeGate::default()
    };
    let paths = [NOTES, r"C:\Users\me\b.docx"];
    let request = with_files("donne les 3 premieres lignes et resume", &paths);
    run(&agent(&model, &tools, &Arc::new(gate)), request).await;
    assert_eq!(parts(&model).len(), 5);
}

/// A path that opens nothing is no other file.
#[tokio::test]
async fn a_file_that_did_not_open_leaves_the_lines_alone() {
    let missing = (NOTES, fakes::Behavior::Fails("not found".to_owned()));
    let turn = then_opens_a_long_one(missing, [vec![], which_lines()]).await;
    assert_eq!(turn.parts, 0);
    assert!(turn.told.starts_with("[Lines 1 to 3 of 1501"));
}

/// Two files of one plan, the long one last.
#[tokio::test]
async fn a_long_file_after_a_short_one_of_its_plan_is_read_too() {
    let both = [
        ("files.read", NOTES),
        ("docx.read_file", r"C:\Users\me\b.docx"),
    ];
    let mut answers = vec![opens(&both)];
    answers.extend(which_lines());
    answers.extend(found_in(5));
    answers.push(says(&["Voilà."]));
    let model = fakes::model(answers);
    let tools = FakeTools::new(&[
        ("jarvis.files", "files.read", returns("un\ndeux\n")),
        ("jarvis.docs", "docx.read_file", returns(&minutes(1_501))),
    ]);
    let gate = fakes::FakeGate {
        opens: vec![("txt", "files.read"), ("docx", "docx.read_file")],
        ..fakes::FakeGate::default()
    };
    let paths = [NOTES, r"C:\Users\me\b.docx"];
    let request = with_files("donne les 3 premieres lignes et resume", &paths);
    run(&agent(&model, &tools, &Arc::new(gate)), request).await;
    assert_eq!(parts(&model).len(), 5);
}

#[tokio::test]
async fn which_lines_cannot_be_asked_so_the_turn_fails() {
    let lost = ChatError::ContextFull("too many tokens".to_owned());
    let model = after_reading(vec![Answer::Fail(lost)]);
    let events = run(
        &agent(&model, &reader(&minutes(1_500)), &Arc::new(opening())),
        with_files("garde les 50 premières lignes", &[NOTES]),
    )
    .await;
    assert_eq!(status(&events).0, TurnStatus::Failed);
    assert_eq!(said(&events), "");
    assert_eq!(model.requests().len(), 2);
}

#[tokio::test(start_paused = true)]
async fn a_stop_ends_the_question_of_which_lines() {
    let model = after_reading(vec![Answer::Hang(fakes::text(&["FIR"]))]);
    let cancel = CancellationToken::new();
    let engine = agent(&model, &reader(&minutes(1_500)), &Arc::new(opening()));
    let request = with_files("garde les 50 premières lignes", &[NOTES]);
    let stop = cancel.clone();
    let asked = Arc::clone(&model);
    let stopping = async move {
        while asked.requests().len() < 2 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        stop.cancel();
    };
    let events = engine.run_turn(request, cancel).collect::<Vec<_>>();
    let (events, ()) = tokio::join!(events, stopping);
    assert_eq!(status(&events).0, TurnStatus::Interrupted);
    assert_eq!(model.requests().len(), 2);
}

#[tokio::test]
async fn the_note_before_the_lines_starts_on_its_own_line() {
    let mut answers = vec![says(&["FIRST 3"]), says(&["FILE"])];
    answers.extend((0..5).map(|_| says(&[" "])));
    answers.push(says(&["Voilà."]));
    let model = after_reading(answers);
    let request = with_files("resume et donne les 3 premieres lignes", &[NOTES]);
    run(
        &agent(&model, &reader(&minutes(1_500)), &Arc::new(opening())),
        request,
    )
    .await;
    let told = told(&model);
    assert!(
        told.contains("gave anything.]\n[The request also"),
        "{told}"
    );
}

#[tokio::test]
async fn a_line_too_long_to_be_given_is_told_so() {
    let mut answers = vec![says(&["FIRST 1"]), says(&["LINES"])];
    answers.extend(found_in(5));
    answers.push(says(&["Voilà."]));
    let model = after_reading(answers);
    let request = with_files("donne la première ligne", &[NOTES]);
    let text = minutes(1_500).replace('\n', " ");
    run(
        &agent(&model, &reader(&text), &Arc::new(opening())),
        request,
    )
    .await;
    let told = told(&model);
    assert!(told.contains("they are too long to be given"), "{told}");
}

#[tokio::test]
async fn many_lines_leave_the_notes_their_half_of_the_room() {
    let mut answers = vec![says(&["LAST 1000"]), says(&["FILE"])];
    answers.extend((0..11).map(|n| {
        if n == 5 {
            says(&[ABOUT, "\n", MOVED])
        } else {
            says(&[ABOUT])
        }
    }));
    answers.push(says(&["Voilà."]));
    // Past what a turn reads: the last lines are the file's all the same.
    let (text, model) = (minutes(7_000), after_reading(answers));
    let request = with_files("resume et donne les 1000 dernieres lignes", &[NOTES]);
    let events = run(
        &agent(&model, &reader(&text), &Arc::new(opening())),
        request,
    )
    .await;

    let told = told(&model);
    let (notes, lines) = told.rsplit_once("]\n").expect("the lines");
    assert!(notes.contains("read its beginning only"), "{notes}");
    let count = format!("je n'en prends que {}.", lines.lines().count());
    assert!(said(&events).contains(&count), "{}", said(&events));
    assert!(text.ends_with(lines), "not the last ones");
    assert!(
        lines.len() > 15_000 && lines.len() < 18_000,
        "{}",
        lines.len()
    );
}

/// Files sent alone name no line: those of an earlier request are not theirs.
#[tokio::test]
async fn files_sent_alone_are_not_asked_which_lines_they_name() {
    let mut answers = found_in(5);
    answers.push(says(&["Voilà."]));
    let model = after_reading(answers);
    run(
        &agent(&model, &reader(&minutes(1_500)), &Arc::new(opening())),
        with_files("", &[NOTES]),
    )
    .await;

    // The call, the parts and the answer.
    assert_eq!(model.requests().len(), 7);
}

/// The model opens one file at a time: the other may still be asked about.
#[tokio::test]
async fn lines_of_one_attached_file_come_with_notes_while_another_is_unread() {
    let mut answers = vec![says(&["FIRST 3"]), says(&["LINES"])];
    answers.extend(found_in(5));
    answers.push(says(&["Voilà."]));
    let model = after_reading(answers);
    run(
        &agent(&model, &reader(&minutes(1_500)), &Arc::new(opening())),
        with_files(
            "donne les 3 premieres lignes de l'un",
            &[NOTES, r"C:\Users\me\b.docx"],
        ),
    )
    .await;

    assert_eq!(parts(&model).len(), 5);
}
