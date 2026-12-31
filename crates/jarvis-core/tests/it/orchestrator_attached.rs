//! A typed request sent with files (`turn.submit`, ADR-0126).

#![expect(
    clippy::unwrap_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::{attached, fakes, orchestrator as support};

use std::sync::Arc;
use std::time::{Duration, Instant};

use attached::{NOTES, opening, opens, user};
use fakes::{Behavior, FakeTools, agent, says};
use jarvis_protocol::{
    AttachedFiles, Command, CommandError, CommandOutcome, Event, EventEnvelope, Lang, TurnStatus,
    UserInput,
};
use support::{ask, next, setup, setup_engine_with_voice, until, until_ended};

/// `count` files.
fn files(count: usize) -> AttachedFiles {
    let paths: Vec<String> = (0..count).map(|n| format!("/home/me/{n}.pdf")).collect();
    AttachedFiles::try_from(paths).unwrap()
}

#[tokio::test]
async fn a_text_sent_with_files_is_a_request_even_when_it_reads_as_a_command() {
    let mut s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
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
            },
            lang: Lang::Fr,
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

/// « Non, dis-moi juste la date » while the files are read: the new request
/// starts at once, nothing of the reading comes after, and the model is told to
/// open the files, which it never saw.
#[tokio::test]
async fn a_new_request_cuts_the_reading_of_the_files_and_opens_them_again() {
    let paths = [
        NOTES.to_owned(),
        NOTES.replace("notes", "suite"),
        NOTES.replace("Documents", "Bureau"),
        NOTES.replace("notes.txt", "photos.zip"),
    ];
    let read_three: Vec<_> = paths[..3]
        .iter()
        .map(|path| ("files.read", path.as_str()))
        .collect();
    let model = fakes::model(vec![opens(&read_three), says(&["Le 14 janvier."])]);
    let tools = FakeTools::new(&[("jarvis.files", "files.read", Behavior::Hangs)]);
    let engine = Arc::new(agent(&model, &tools, &Arc::new(opening())));
    let (orchestrator, mut events, _voice) = setup_engine_with_voice(engine, false);
    let read = UserInput::Text {
        text: "Résume ces fichiers stp".to_owned(),
        attachments: Some(AttachedFiles::try_from(paths.to_vec()).unwrap()),
    };
    let first = orchestrator.submit(read.clone()).await.unwrap();
    for _ in 0..3 {
        let opens = |envelope: &EventEnvelope| matches!(envelope.event, Event::ToolCall { .. });
        until(&mut events, opens).await;
    }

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
    assert_eq!(session.turns[0].tool_calls.len(), 3);
    assert_eq!(session.turns[0].tool_results, []);
    assert_eq!(session.turns[1].output, "Le 14 janvier.");
    let request = model.requests().pop().unwrap();
    let (text, _) = user(request.messages.last().unwrap());
    assert!(text.contains("files opened earlier"), "{text}");
    assert!(text.contains("notes.txt"), "{text}");
    assert!(text.contains("suite.txt"), "{text}");
    assert!(text.contains("Bureau"), "{text}");
    // The model did not open this one.
    assert!(!text.contains("photos.zip"), "{text}");
}
