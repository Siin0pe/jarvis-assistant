//! The lines of a long file a request names by their place are given as they
//! are, and Jarvis says itself how many it takes (ADR-0179).

use crate::support::{attached, fakes, long_file};

use std::sync::Arc;

use attached::{NOTES, opening, said, with_files};
use fakes::{FakeTools, MockChatModel, agent, returns, run, says};
use jarvis_protocol::{ChatMessage, ChatRequest, EngineEvent, Sampling, ToolContent};
use long_file::{ABOUT, MOVED, found_in, minutes, parts, reader, told};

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
        let model = fakes::model(vec![says(&[named]), says(&["LINES"]), says(&["Voilà."])]);
        let request = with_files("garde les 50 premières lignes", &[NOTES]);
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
        assert!(requests[..2].iter().all(certain));
        let ChatMessage::User(asked) = &requests[0].messages[1] else {
            panic!("the request");
        };
        let ToolContent::Text { text: asked } = &asked[0] else {
            panic!("a text");
        };
        assert_eq!(asked, "The user's request: garde les 50 premières lignes");
    }
}

#[tokio::test]
async fn a_request_that_asks_more_than_lines_has_the_file_read_too() {
    // Anything but « LINES » does, not « FILE » alone.
    let mut answers = vec![says(&["FIRST 3"]), says(&["FILE."])];
    answers.extend(found_in(5));
    answers.push(says(&["Voilà."]));
    let (text, model) = (minutes(1_500), fakes::model(answers));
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
    let model = fakes::model(vec![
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
        (r"C:\Users\me\b.pptx", "pptx", "pptx.read_file"),
    ] {
        let mut answers = found_in(5);
        answers.push(says(&["Voilà."]));
        let model = fakes::model(answers);
        read_with(&model, &minutes(1_500), (file, extension, tool)).await;

        // The parts and the answer: which lines it names is not asked.
        assert_eq!(model.requests().len(), 6, "{file}");
        assert_eq!(parts(&model).len(), 5, "{file}");
        assert!(told(&model).starts_with("[Jarvis read this whole file"));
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
        let model = fakes::model(answers);
        let events = read_with(&model, &text, pdf).await;
        assert!(told(&model).contains("read its beginning only"), "{named}");
        assert!(said(&events).starts_with("b.pdf"), "{}", said(&events));
    }
    let model = fakes::model(vec![
        says(&["FIRST 3"]),
        says(&["LINES"]),
        says(&["Voilà."]),
    ]);
    read_with(&model, &text, pdf).await;
    assert!(told(&model).starts_with("[Lines 1 to 3 of 4000"));
}

#[tokio::test]
async fn a_line_too_long_to_be_given_is_told_so() {
    let mut answers = vec![says(&["FIRST 1"]), says(&["LINES"])];
    answers.extend(found_in(5));
    answers.push(says(&["Voilà."]));
    let model = fakes::model(answers);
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
    let (text, model) = (minutes(7_000), fakes::model(answers));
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
