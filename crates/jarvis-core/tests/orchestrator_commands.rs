//! The orchestrator's commands (spec §6.7): `turn.submit`,
//! `turn.interrupt`, `speech.stop`, `voice.output`, `profile.list`,
//! `profile.select`; any other command is given back.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/orchestrator.rs"]
mod support;

use fakes::{Answer, FakeTools, profile, says, text};
use jarvis_protocol::mock::MockModelServer;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, ModelProfileId, ModelServer, TurnId, TurnStatus,
};
use support::{FakeProfiles, ask, next, setup, until_ended};

#[tokio::test]
async fn turn_submit_starts_a_turn() {
    let mut s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let outcome = s
        .orchestrator
        .try_handle(Command::TurnSubmit { text: "x".into() })
        .await
        .unwrap();
    let CommandOutcome::TurnStarted { turn_id } = outcome else {
        panic!("{outcome:?}");
    };
    until_ended(&mut s.events, &turn_id).await;
}

#[tokio::test]
async fn turn_submit_is_refused_while_the_model_is_not_ready() {
    let mut s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let server = MockModelServer::default();
    let _relay = s.orchestrator.relay_model_health(&server);
    next(&mut s.events).await; // model.health: stopped

    let outcome = s
        .orchestrator
        .try_handle(Command::TurnSubmit { text: "x".into() })
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::ModelUnavailable
        }
    );

    server.start(&profile()).await.unwrap();
    next(&mut s.events).await; // model.health: ready
    let outcome = s
        .orchestrator
        .try_handle(Command::TurnSubmit { text: "x".into() })
        .await
        .unwrap();
    assert!(matches!(outcome, CommandOutcome::TurnStarted { .. }));
}

#[tokio::test]
async fn turn_interrupt_accepts_a_known_turn_and_refuses_an_unknown_one() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Je"]))],
        FakeTools::new(&[]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("x")).await;
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}

    let outcome = s
        .orchestrator
        .try_handle(Command::TurnInterrupt {
            turn_id: turn_id.clone(),
        })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    let ended = until_ended(&mut s.events, &turn_id).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));

    let unknown = TurnId::new("t-unknown");
    let outcome = s
        .orchestrator
        .try_handle(Command::TurnInterrupt {
            turn_id: unknown.clone(),
        })
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::UnknownTurn { turn_id: unknown }
        }
    );
}

#[tokio::test]
async fn speech_stop_and_voice_output_reach_the_voice() {
    let mut s = setup(Vec::new(), FakeTools::new(&[]), true);
    let outcome = s
        .orchestrator
        .try_handle(Command::SpeechStop)
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(s.voice.stops(), 1);

    let outcome = s
        .orchestrator
        .try_handle(Command::VoiceOutput { enabled: false })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    assert_eq!(
        next(&mut s.events).await.event,
        Event::VoiceOutput { enabled: false }
    );
    assert_eq!(s.voice.stops(), 2);
}

#[tokio::test]
async fn profile_list_names_the_active_profile() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    let outcome = s
        .orchestrator
        .try_handle(Command::ProfileList)
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Profiles {
            profiles: vec![profile(), FakeProfiles::light()],
            active: ModelProfileId::new("standard"),
        }
    );
}

#[tokio::test]
async fn profile_select_ends_the_turn_and_the_next_one_runs_on_the_new_profile() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Je"])), says(&["b"])],
        FakeTools::new(&[]),
        false,
    );
    let first = s.orchestrator.submit(ask("x")).await;
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}

    let outcome = s
        .orchestrator
        .try_handle(Command::ProfileSelect {
            profile: ModelProfileId::new("light"),
        })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    // The running turn ended first, as for any new request.
    let ended = until_ended(&mut s.events, &first).await;
    assert!(matches!(
        ended.last().unwrap().event,
        Event::TurnEnded {
            status: TurnStatus::Interrupted,
            ..
        }
    ));
    assert_eq!(s.profiles.selected(), [ModelProfileId::new("light")]);

    let second = s.orchestrator.submit(ask("y")).await;
    until_ended(&mut s.events, &second).await;
    let models: Vec<String> = s.model.requests().into_iter().map(|r| r.model).collect();
    assert_eq!(models, ["standard", "light"]);
    assert_eq!(s.orchestrator.session().profile.as_str(), "light");
}

#[tokio::test]
async fn an_unknown_profile_is_refused_without_cutting_the_turn() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Je"]))],
        FakeTools::new(&[]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("x")).await;
    while !matches!(next(&mut s.events).await.event, Event::TurnDelta { .. }) {}
    let unknown = ModelProfileId::new("huge");
    let outcome = s
        .orchestrator
        .try_handle(Command::ProfileSelect {
            profile: unknown.clone(),
        })
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::UnknownProfile { profile: unknown }
        }
    );
    // A mistyped name never cuts the answer in progress.
    assert!(s.events.try_recv().is_err(), "the turn was touched");
    assert_eq!(
        s.orchestrator.session().turns[0].status,
        TurnStatus::Running
    );
    assert_eq!(s.profiles.selected(), []);
    s.orchestrator.interrupt(&turn_id).await.unwrap();
}

#[tokio::test]
async fn another_services_command_is_given_back() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    assert_eq!(
        s.orchestrator.try_handle(Command::MemoryClear).await,
        Err(Command::MemoryClear)
    );
}
