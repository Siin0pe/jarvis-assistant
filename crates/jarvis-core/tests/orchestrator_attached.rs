//! A typed request sent with files (`turn.submit`, ADR-0126).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use fakes::{FakeTools, says};
use jarvis_protocol::{AttachedFiles, Command, CommandError, CommandOutcome, Event, UserInput};
use support::{next, setup};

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
