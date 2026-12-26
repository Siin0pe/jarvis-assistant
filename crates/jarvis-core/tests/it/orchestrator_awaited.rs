//! What leaves a plugin's wait without the model: « stop » and « merci » said,
//! « pause » said or typed, « Arrêter » and the pause of the HUD. The next
//! request is answered at once, and the turn recorded again without it
//! (JAR-478, ADR-0155).

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::time::Duration;

use fakes::{Answer, Behavior, FakeTools, calls, says, text};
use jarvis_protocol::{
    Awaits, Command, CommandOutcome, Event, Lang, Timestamp, TurnId, VoiceEvent, VoiceHealth,
};
use serde_json::json;
use support::{NOW_MS, Setup, ask, said, setup, spoken_turn, until, until_ended, wake};

fn quiz() -> std::sync::Arc<FakeTools> {
    let awaits = Awaits {
        tool: "study.quiz_answer".to_owned(),
        arguments: json!({ "quizId": "q1" }),
        question: Some("Qui ?".to_owned()),
    };
    FakeTools::new(&[
        ("jarvis.study", "study.quiz_start", Behavior::Asks(awaits)),
        ("jarvis.study", "study.quiz_answer", Behavior::Hangs),
    ])
}

/// A conversation whose first, spoken turn asked a question, then as many
/// answers of the model as `then` holds.
async fn asked(then: &[&str]) -> (Setup, TurnId) {
    let mut answers = vec![calls(&[("study.quiz_start", "{}")]), says(&["Qui ?"])];
    answers.extend(then.iter().map(|answer| says(&[answer])));
    let mut s = setup(answers, quiz(), true);
    // Its task goes on once the handle is dropped, until the orchestrator is.
    drop(s.orchestrator.listen().unwrap());
    wake(&s.orchestrator, &mut s.events).await;
    let first = spoken_turn(&mut s, "Interroge-moi.", Lang::Fr).await;
    (s, first)
}

/// Whether the question's turn still waits, as recorded.
async fn waits(s: &Setup, first: &TurnId) -> bool {
    let id = s.orchestrator.session_id().unwrap();
    let session = s.sessions.load(id).await.unwrap().expect("recorded");
    session
        .turns
        .iter()
        .filter(|turn| &turn.id == first)
        .flat_map(|turn| &turn.tool_results)
        .any(|result| result.awaits.is_some())
}

/// Returns once the question's turn waits no more.
async fn left(s: &Setup, first: &TurnId) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while waits(s, first).await {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the wait was never forgotten");
}

/// How many times the model is asked for the request after the question.
async fn next_request(s: &mut Setup) -> usize {
    let before = s.model.requests().len();
    let next = s.orchestrator.submit(ask("Victor Hugo")).await.unwrap();
    until_ended(&mut s.events, &next).await;
    s.model.requests().len() - before
}

#[tokio::test]
async fn an_answer_is_held_to_the_question_until_the_user_leaves() {
    let (mut s, first) = asked(&["Bravo.", "Bravo."]).await;
    assert!(waits(&s, &first).await);
    assert_eq!(next_request(&mut s).await, 2);
}

#[tokio::test]
async fn a_word_said_to_leave_frees_the_next_request() {
    for words in ["Stop.", "Arrête.", "Attends.", "Pause.", "Merci."] {
        let (mut s, first) = asked(&["Bravo."]).await;
        s.voice.emit(said(words, Lang::Fr));
        left(&s, &first).await;
        assert_eq!(next_request(&mut s).await, 1, "{words}");
    }
}

#[tokio::test]
async fn a_pause_or_a_stop_from_the_screen_frees_the_next_request() {
    let typed = Command::TurnSubmit {
        text: "pause".to_owned(),
        attachments: None,
    };
    for command in [typed, Command::ListenPause, Command::ConversationSuspend] {
        let (mut s, first) = asked(&["Bravo."]).await;
        assert_eq!(
            s.orchestrator.try_handle(command.clone()).await,
            Ok(CommandOutcome::Accepted),
            "{command:?}"
        );
        left(&s, &first).await;
        assert_eq!(next_request(&mut s).await, 1, "{command:?}");
    }
}

#[tokio::test]
async fn a_stop_said_over_the_turn_that_asks_frees_the_next_request() {
    let answers = vec![
        calls(&[("study.quiz_start", "{}")]),
        Answer::Hang(text(&["Qui"])),
        says(&["Bravo."]),
    ];
    let mut s = setup(answers, quiz(), true);
    // Its task goes on once the handle is dropped, until the orchestrator is.
    drop(s.orchestrator.listen().unwrap());
    wake(&s.orchestrator, &mut s.events).await;
    let first = s.orchestrator.submit(ask("Interroge-moi.")).await.unwrap();
    // The tool has declared its wait once the model is asked again.
    tokio::time::timeout(Duration::from_secs(5), async {
        while s.model.requests().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
    .await
    .expect("the turn never went on");
    s.voice.emit(said("Stop.", Lang::Fr));
    until_ended(&mut s.events, &first).await;
    left(&s, &first).await;
    assert_eq!(next_request(&mut s).await, 1);
}

#[tokio::test]
async fn a_stop_heard_once_the_next_turn_runs_keeps_the_wait() {
    let mut s = setup(
        vec![
            calls(&[("study.quiz_start", "{}")]),
            says(&["Qui ?"]),
            Answer::Hang(text(&["Victor"])),
        ],
        quiz(),
        true,
    );
    drop(s.orchestrator.listen().unwrap());
    wake(&s.orchestrator, &mut s.events).await;
    let first = spoken_turn(&mut s, "Interroge-moi.", Lang::Fr).await;
    s.orchestrator.submit(ask("Victor Hugo")).await.unwrap();

    // Said before that request: its transcript comes late.
    s.voice.emit(VoiceEvent::Final {
        text: "Stop.".into(),
        lang: Lang::Fr,
        speech_end_ms: Timestamp::new(NOW_MS - 1),
    });
    // The voice's events are handled in order: this one comes after it.
    s.voice.emit(VoiceEvent::Health {
        health: VoiceHealth::NoDevice,
    });
    until(&mut s.events, |envelope| {
        matches!(envelope.event, Event::VoiceHealth { .. })
    })
    .await;
    assert!(waits(&s, &first).await);
}
