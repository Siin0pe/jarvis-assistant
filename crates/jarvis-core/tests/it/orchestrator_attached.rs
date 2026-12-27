//! A typed request sent with files (`turn.submit`, ADR-0126).

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::{attached, fakes, orchestrator as support, sessions};

use std::sync::Arc;
use std::time::{Duration, Instant};

use attached::{NOTES, opening, user};
use fakes::{Answer, FakeTools, agent, returns, says};
use jarvis_protocol::{
    AttachedFiles, ChatError, Command, CommandError, CommandOutcome, Event, EventEnvelope,
    TurnStatus, UserInput,
};
use sessions::handle;
use support::{ask, next, setup, setup_engine_with_voice, until, until_ended};

/// `count` files.
fn files(count: usize) -> AttachedFiles {
    let paths: Vec<String> = (0..count).map(|n| format!("/home/me/{n}.pdf")).collect();
    AttachedFiles::try_from(paths).unwrap()
}

#[tokio::test]
async fn a_text_sent_with_files_is_a_request_even_when_it_reads_as_a_command() {
    let mut s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    // Alone, this text pauses listening without the model.
    let text = "Laisse-moi tranquille".to_owned();
    let submit = Command::TurnSubmit {
        text: text.clone(),
        attachments: Some(files(10)),
    };
    let outcome = s.orchestrator.try_handle(submit).await.unwrap();
    assert!(
        matches!(outcome, CommandOutcome::TurnStarted { .. }),
        "{outcome:?}"
    );
    assert_eq!(
        next(&mut s.events).await.event,
        Event::TurnStarted {
            input: UserInput::Text {
                text,
                attachments: Some(files(10)),
            }
        }
    );
}

#[tokio::test]
async fn too_many_files_are_refused_with_the_reason_and_no_turn_starts() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    let submit = Command::TurnSubmit {
        text: "Compare".to_owned(),
        attachments: Some(files(11)),
    };
    assert_eq!(
        s.orchestrator.try_handle(submit).await.unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::InvalidArgument {
                reason: "Je prends 10 fichiers au plus par demande.".to_owned()
            }
        }
    );
    assert_eq!(s.orchestrator.session().turns.len(), 0);
}

#[tokio::test]
async fn more_images_than_the_model_sees_together_are_refused() {
    let photos = |count: usize| {
        let mut paths: Vec<String> = (0..count).map(|n| format!("/photos/{n}.JPG")).collect();
        paths.push("/home/me/notes.txt".to_owned());
        Command::TurnSubmit {
            text: String::new(),
            attachments: Some(AttachedFiles::try_from(paths).unwrap()),
        }
    };
    let s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    assert_eq!(
        s.orchestrator.try_handle(photos(5)).await.unwrap(),
        CommandOutcome::Rejected {
            error: CommandError::InvalidArgument {
                reason: "Je regarde 4 images au plus par demande.".to_owned()
            }
        }
    );
    let outcome = s.orchestrator.try_handle(photos(4)).await.unwrap();
    assert!(
        matches!(outcome, CommandOutcome::TurnStarted { .. }),
        "{outcome:?}"
    );
}

/// « Non, dis-moi juste la date » while a long file is read in parts: the new
/// request starts at once, nothing of the reading comes after, and the model is
/// told to open the file, which it never saw.
#[tokio::test]
async fn a_new_request_cuts_the_reading_of_a_long_file_and_opens_it_again() {
    let model = fakes::model(vec![
        Answer::Hang(fakes::text(&["Au"])),
        says(&["Le 14 janvier."]),
    ]);
    let long = "Le groupe a relu le dossier et n'a rien à y ajouter.\n".repeat(2_000);
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns(&long))]);
    let engine = Arc::new(agent(&model, &tools, &Arc::new(opening())));
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine, false);
    let paths = [
        NOTES.to_owned(),
        NOTES.replace("notes", "suite"),
        NOTES.replace("Documents", "Bureau"),
        NOTES.replace("notes.txt", "photos.zip"),
    ];
    let read = UserInput::Text {
        text: "Résume ces fichiers stp".to_owned(),
        attachments: Some(AttachedFiles::try_from(paths.to_vec()).unwrap()),
    };
    let first = orchestrator.submit(read.clone()).await.unwrap();
    let in_parts = |envelope: &EventEnvelope| matches!(envelope.event, Event::ToolProgress { .. });
    until(&mut events, in_parts).await;

    let asked = Instant::now();
    let second = orchestrator
        .submit(ask("Non, dis-moi juste la date"))
        .await
        .unwrap();
    let took = asked.elapsed();
    assert!(took < Duration::from_millis(200), "replaced in {took:?}");
    let seen = until_ended(&mut events, &second).await;

    let mut of_first = seen.iter().filter(|e| e.turn_id.as_ref() == Some(&first));
    let ends = matches!(
        of_first.next_back().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    );
    assert!(ends, "something came after its end: {seen:?}");
    let session = orchestrator.session();
    assert_eq!(session.turns[0].input, read);
    assert_eq!(session.turns[0].tool_calls.len(), 1);
    assert_eq!(session.turns[0].tool_results, []);
    assert_eq!(session.turns[1].output, "Le 14 janvier.");
    let request = model.requests().pop().unwrap();
    let (text, _) = user(request.messages.last().unwrap());
    assert!(text.contains("files opened earlier"), "{text}");
    assert!(text.contains("notes.txt"), "{text}");
    // Their turn to be opened had not come.
    assert!(text.contains("suite.txt"), "{text}");
    assert!(text.contains("Bureau"), "{text}");
    // Nothing opens this one.
    assert!(!text.contains("photos.zip"), "{text}");
}

/// The model server fails while it reads a part: « réessaie » opens the file
/// again.
#[tokio::test]
async fn a_request_after_a_reading_that_failed_opens_the_file_again() {
    let lost = ChatError::Connection("the model server stopped".to_owned());
    let model = fakes::model(vec![Answer::Fail(lost), says(&["Il parle de pain."])]);
    let long = "Le groupe a relu le dossier et n'a rien à y ajouter.\n".repeat(2_000);
    let tools = FakeTools::new(&[("jarvis.files", "files.read", returns(&long))]);
    let engine = Arc::new(agent(&model, &tools, &Arc::new(opening())));
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine, false);
    let read = UserInput::Text {
        text: "Résume ce fichier stp".to_owned(),
        attachments: Some(AttachedFiles::try_from(vec![NOTES.to_owned()]).unwrap()),
    };
    let first = orchestrator.submit(read).await.unwrap();
    until_ended(&mut events, &first).await;
    let second = orchestrator.submit(ask("réessaie stp")).await.unwrap();
    until_ended(&mut events, &second).await;

    let session = orchestrator.session();
    assert_eq!(session.turns[0].status, TurnStatus::Failed);
    assert_eq!(session.turns[0].tool_results, []);
    let request = model.requests().pop().unwrap();
    let (text, _) = user(request.messages.last().unwrap());
    assert!(text.contains("files opened earlier"), "{text}");
    assert!(text.contains("notes.txt"), "{text}");
}

/// The recent exchanges name what was asked, as the history does.
#[tokio::test]
async fn files_sent_alone_are_named_in_the_recent_exchanges() {
    let mut s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let submit = Command::TurnSubmit {
        text: String::new(),
        attachments: Some(files(2)),
    };
    let outcome = s.orchestrator.try_handle(submit).await.unwrap();
    let CommandOutcome::TurnStarted { turn_id } = outcome else {
        panic!("no turn: {outcome:?}");
    };
    until_ended(&mut s.events, &turn_id).await;
    let session_id = s.orchestrator.session().id;
    handle(&s.orchestrator, Command::ListenStop).await;
    handle(&s.orchestrator, Command::HistoryResume { session_id }).await;

    let resumed = until(
        &mut s.events,
        |e| matches!(&e.event, Event::SessionChanged { exchanges } if !exchanges.is_empty()),
    )
    .await
    .pop()
    .unwrap();
    let Event::SessionChanged { exchanges } = resumed.event else {
        unreachable!("only that event ends the wait");
    };
    assert_eq!(exchanges[0].request.as_deref(), Some("0.pdf, 1.pdf"));
}
