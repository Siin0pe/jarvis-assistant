//! The study server as the core starts it: a real child process over stdio.

use crate::support::fixtures;
use crate::support::session::{run, run_in, start, start_in, text};

use jarvis_protocol::{Lang, ToolOutcome};
use serde_json::json;

#[tokio::test]
async fn a_docx_course_reads_page_by_page_and_the_sheet_is_written() {
    let dir = tempfile::tempdir().expect("a folder");
    let docx = fixtures::write_docx(dir.path())
        .to_string_lossy()
        .into_owned();
    let session = start().await;
    let names: Vec<&str> = session
        .tools()
        .iter()
        .map(|tool| tool.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "study.read_course",
            "study.write_sheet",
            "study.write_exercises",
            "study.quiz_start",
            "study.quiz_answer",
            "study.quiz_score",
            "study.decks",
            "study.cards_due",
            "study.add_card",
            "study.review_card",
        ]
    );

    let read = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": docx }),
    )
    .await;
    assert_eq!(read.outcome, ToolOutcome::Done, "{read:?}");
    let body = text(&read);
    assert!(body.contains("(Word, 3 pages)"), "{body}");
    assert!(body.contains("[Page 1]\nPremière page\nSuite"), "{body}");
    assert!(body.contains("[Page 2]\nDeuxième page"), "{body}");
    assert!(body.contains("[Page 3]\nTroisième page"), "{body}");

    let sheet = dir.path().join("fiche.docx").to_string_lossy().into_owned();
    let write = run(
        session.as_ref(),
        "study.write_sheet",
        json!({
            "path": sheet,
            "format": "docx",
            "open": false,
            "language": "fr",
            "title": "Fiche de révision",
            "sections": [{ "heading": "Notions", "points": ["Une notion"], "pages": "page 1" }]
        }),
    )
    .await;
    assert_eq!(write.outcome, ToolOutcome::Done, "{write:?}");
    assert!(
        text(&write).contains("Wrote the revision sheet \"Fiche de révision\" as a Word document"),
        "{write:?}"
    );
    assert!(!text(&write).contains("Tell the user"), "{write:?}");
    let written = jarvis_ooxml::docx::read(&sheet).expect("the sheet reads");
    assert!(written.contains("Fiche de révision"), "{written}");
    assert!(written.contains("Notions"), "{written}");
    assert!(written.contains("Une notion"), "{written}");
    assert!(written.contains("Source : page 1"), "{written}");
    session.stop().await;
}

#[tokio::test]
async fn a_sheet_without_a_language_is_refused_and_its_labels_follow_the_given_one() {
    let dir = tempfile::tempdir().expect("a folder");
    let sheet = dir.path().join("sheet.docx").to_string_lossy().into_owned();
    let session = start().await;
    let missing = run_in(
        session.as_ref(),
        Lang::En,
        "study.write_sheet",
        json!({
            "path": sheet,
            "format": "docx",
            "open": false,
            "title": "Pointers",
            "sections": [{ "heading": "Declaring", "points": ["A star."], "pages": "page 1" }],
            "pitfalls": ["NULL."]
        }),
    )
    .await;
    assert_eq!(missing.outcome, ToolOutcome::Failed, "{missing:?}");
    assert!(text(&missing).contains("language"), "{missing:?}");
    assert!(!std::path::Path::new(&sheet).exists());
    let write = run(
        session.as_ref(),
        "study.write_sheet",
        json!({
            "path": sheet,
            "format": "docx",
            "open": false,
            "language": "en",
            "title": "Pointers",
            "sections": [{ "heading": "Declaring", "points": ["A star."], "pages": "page 1" }],
            "pitfalls": ["NULL."]
        }),
    )
    .await;
    assert_eq!(write.outcome, ToolOutcome::Done, "{write:?}");
    let written = jarvis_ooxml::docx::read(&sheet).expect("the sheet reads");
    assert!(written.contains("Pitfalls"), "{written}");
    assert!(written.contains("Source: page 1"), "{written}");
    session.stop().await;
}

#[tokio::test]
async fn exercises_without_a_language_are_refused_and_take_the_given_one() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("set.docx").to_string_lossy().into_owned();
    let session = start().await;
    let missing = run_in(
        session.as_ref(),
        Lang::En,
        "study.write_exercises",
        json!({
            "path": path,
            "format": "docx",
            "open": false,
            "title": "Pointers",
            "exercises": [{ "level": "easy", "statement": "What is a star?", "answer": "A pointer." }]
        }),
    )
    .await;
    assert_eq!(missing.outcome, ToolOutcome::Failed, "{missing:?}");
    assert!(text(&missing).contains("language"), "{missing:?}");
    assert!(!std::path::Path::new(&path).exists());
    let write = run(
        session.as_ref(),
        "study.write_exercises",
        json!({
            "path": path,
            "format": "docx",
            "open": false,
            "language": "en",
            "title": "Pointers",
            "exercises": [{ "level": "easy", "statement": "What is a star?", "answer": "A pointer." }]
        }),
    )
    .await;
    assert_eq!(write.outcome, ToolOutcome::Done, "{write:?}");
    let written = jarvis_ooxml::docx::read(&path).expect("the exercises read");
    assert!(written.contains("Exercise 1"), "{written}");
    let correction = dir.path().join("set-answers.docx");
    assert!(correction.is_file(), "{write:?}");
    session.stop().await;
}

#[tokio::test]
async fn a_pdf_and_a_presentation_are_read_with_their_pages() {
    let dir = tempfile::tempdir().expect("a folder");
    let pdf = fixtures::write_pdf(dir.path())
        .to_string_lossy()
        .into_owned();
    let pptx = fixtures::write_pptx(dir.path())
        .to_string_lossy()
        .into_owned();
    let session = start().await;

    let read = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": pdf }),
    )
    .await;
    assert_eq!(read.outcome, ToolOutcome::Done, "{read:?}");
    let body = text(&read);
    assert!(body.contains("(PDF, 2 pages)"), "{body}");
    assert!(body.contains("[Page 1]"), "{body}");
    assert!(body.contains("First page"), "{body}");
    assert!(body.contains("[Page 2]"), "{body}");
    assert!(body.contains("Second page"), "{body}");

    let read = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": pptx }),
    )
    .await;
    assert_eq!(read.outcome, ToolOutcome::Done, "{read:?}");
    let body = text(&read);
    assert!(body.contains("(PowerPoint, 2 slides)"), "{body}");
    assert!(body.contains("[Slide 1]\nDeuxième diapositive"), "{body}");
    assert!(body.contains("[Slide 2]\nPremière diapositive"), "{body}");
    session.stop().await;
}

#[tokio::test]
async fn a_file_that_is_not_a_course_is_refused() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("notes.txt");
    std::fs::write(&path, "not a course").expect("the file is written");
    let session = start().await;
    let result = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": path.to_string_lossy().into_owned() }),
    )
    .await;
    assert_eq!(result.outcome, ToolOutcome::Failed, "{result:?}");
    assert!(text(&result).contains("unsupported_format"), "{result:?}");
    session.stop().await;
}

#[tokio::test]
async fn a_sheet_is_laid_out_as_a_pdf_the_course_reader_reads_back() {
    let dir = tempfile::tempdir().expect("a folder");
    let sheet = dir
        .path()
        .join("TP Pointeurs - fiche.pdf")
        .to_string_lossy()
        .into_owned();
    let session = start().await;
    let write = run(
        session.as_ref(),
        "study.write_sheet",
        json!({
            "path": sheet,
            "open": false,
            "language": "fr",
            "title": "Pointers in C",
            "course": "TP Pointeurs",
            "keyPoints": ["A pointer holds an address."],
            "sections": [{
                "heading": "Declaring a pointer",
                "points": ["Use a star after the type."],
                "examples": [{ "code": "int x = 42;\nint *p = &x;", "codeLanguage": "c" }],
                "pages": "page 2"
            }],
            "pitfalls": ["Dereferencing NULL."],
            "summary": "A pointer is a typed address."
        }),
    )
    .await;
    assert_eq!(write.outcome, ToolOutcome::Done, "{write:?}");
    assert!(text(&write).contains("as a PDF file"), "{write:?}");
    let read = run(
        session.as_ref(),
        "study.read_course",
        json!({ "path": sheet }),
    )
    .await;
    assert_eq!(read.outcome, ToolOutcome::Done, "{read:?}");
    let body = text(&read);
    for expected in [
        "(PDF, 1 pages)",
        "Pointers in C",
        "A pointer holds an address.",
        "Declaring a pointer",
        "Dereferencing NULL.",
        "A pointer is a typed address.",
    ] {
        assert!(body.contains(expected), "{expected:?} in {body}");
    }
    session.stop().await;
}

#[tokio::test]
async fn a_sheet_whose_path_does_not_suit_its_format_writes_nothing() {
    let dir = tempfile::tempdir().expect("a folder");
    let sheet = dir.path().join("fiche.docx").to_string_lossy().into_owned();
    let session = start().await;
    let write = run(
        session.as_ref(),
        "study.write_sheet",
        json!({
            "path": sheet,
            "open": false,
            "language": "fr",
            "title": "Fiche",
            "sections": [{ "heading": "Notions", "points": ["Une notion"] }]
        }),
    )
    .await;
    assert_eq!(write.outcome, ToolOutcome::Failed, "{write:?}");
    assert!(text(&write).contains("does not end in .pdf"), "{write:?}");
    assert!(!std::path::Path::new(&sheet).exists());
    session.stop().await;
}

#[tokio::test]
async fn a_card_added_is_due_today_and_a_known_one_is_kept_for_later() {
    let data = tempfile::tempdir().expect("a data folder");
    let session = start_in(data.path()).await;
    let added = run(
        session.as_ref(),
        "study.add_card",
        json!({ "deck": "Histoire", "front": "Prise de la Bastille ?", "back": "1789" }),
    )
    .await;
    assert_eq!(added.outcome, ToolOutcome::Done, "{added:?}");
    assert_eq!(text(&added), "Card 1 added to « Histoire », due today.");
    let due = run(session.as_ref(), "study.cards_due", json!({})).await;
    assert_eq!(
        text(&due),
        "Cards due today: 1\n- card 1 in « Histoire »\n  Q: Prise de la Bastille ?\n  A: 1789"
    );
    let reviewed = run(
        session.as_ref(),
        "study.review_card",
        json!({ "id": 1, "known": true }),
    )
    .await;
    assert_eq!(reviewed.outcome, ToolOutcome::Done, "{reviewed:?}");
    let due = run(session.as_ref(), "study.cards_due", json!({})).await;
    assert_eq!(text(&due), "No card due today.");
    session.stop().await;

    // The cards are the plugin's own record: a new server reads them back.
    let session = start_in(data.path()).await;
    let decks = run(session.as_ref(), "study.decks", json!({})).await;
    assert_eq!(text(&decks), "Decks:\n- « Histoire »: 1 card, 0 due today");
    let unknown = run(
        session.as_ref(),
        "study.review_card",
        json!({ "id": 7, "known": false }),
    )
    .await;
    assert_eq!(unknown.outcome, ToolOutcome::Failed, "{unknown:?}");
    session.stop().await;
}
