//! The orchestrator as the update sees the turns: `between_turns` runs its
//! work only when no turn runs. While it does, no turn starts and nothing
//! waits: a request is refused and an interrupt answers at once.

#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code outside #[test] functions"
)]

#[path = "support/fakes.rs"]
mod fakes;
#[path = "support/permissions.rs"]
mod gates;
#[path = "support/settings_tool.rs"]
mod rig;
#[path = "support/orchestrator.rs"]
mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use fakes::Answer;
use gates::settings;
use jarvis_core::{BetweenAnswers, Orchestrator, Turns};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, EventEnvelope, LatencyStats, ModelProfileId,
    PluginId, TurnId, TurnStatus, VoiceEvent,
};
use serde_json::json;
use support::{
    DrivenEngine, ask, done, eventually, said, setup_engine, setup_engine_with_voice, until,
    until_ended, wake,
};
use tokio::sync::{broadcast, oneshot};
use tokio::task::JoinHandle;

/// An install held until the test lets it go.
struct Install {
    release: oneshot::Sender<()>,
    task: JoinHandle<bool>,
}

/// Starts an install and returns once its work runs.
async fn install(orchestrator: &Arc<Orchestrator>) -> Install {
    let (release, released) = oneshot::channel::<()>();
    let (started, work_started) = oneshot::channel::<()>();
    let work = Box::pin(async move {
        started.send(()).unwrap();
        released.await.unwrap();
    });
    let task = {
        let orchestrator = Arc::clone(orchestrator);
        tokio::spawn(async move { orchestrator.between_turns(work).await })
    };
    work_started.await.unwrap();
    Install { release, task }
}

impl Install {
    async fn end(self) {
        self.release.send(()).unwrap();
        assert!(self.task.await.unwrap(), "the work ran");
    }
}

/// `command`'s outcome, which must not wait for the install.
async fn at_once(orchestrator: &Orchestrator, command: Command) -> CommandOutcome {
    tokio::time::timeout(Duration::from_millis(200), orchestrator.try_handle(command))
        .await
        .expect("answered during the install")
        .unwrap()
}

fn refused() -> CommandOutcome {
    CommandOutcome::Rejected {
        error: CommandError::UpdateInstalling,
    }
}

/// Whether a turn started among the events published so far.
fn turn_started(events: &mut broadcast::Receiver<EventEnvelope>) -> bool {
    let mut started = false;
    while let Ok(envelope) = events.try_recv() {
        started |= matches!(envelope.event, Event::TurnStarted { .. });
    }
    started
}

#[tokio::test]
async fn nothing_runs_while_a_turn_is_running() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, _events) = setup_engine(engine);
    orchestrator.submit(ask("raconte")).await.unwrap();

    let ran = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&ran);
    let work = Box::pin(async move { flag.store(true, Ordering::SeqCst) });
    assert!(!orchestrator.between_turns(work).await, "a turn is running");
    assert!(!ran.load(Ordering::SeqCst), "the work must not start");
}

#[tokio::test]
async fn a_request_made_during_an_install_is_refused_and_starts_no_turn() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events) = setup_engine(engine.clone());
    // A conversation recorded, then one open.
    let first = orchestrator.submit(ask("un")).await.unwrap();
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &first).await;
    let recorded = orchestrator.session_id().unwrap();
    orchestrator.close_session().await;
    let second = orchestrator.submit(ask("deux")).await.unwrap();
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &second).await;
    let open = orchestrator.session_id().unwrap();
    let profile = orchestrator.active_profile();

    let held = install(&orchestrator).await;
    assert!(!turn_started(&mut events));
    assert!(
        !orchestrator.between_turns(Box::pin(async {})).await,
        "a second install"
    );

    let submitted = orchestrator.submit(ask("trois")).await;
    assert_eq!(submitted, Err(CommandError::UpdateInstalling));
    for command in [
        Command::TurnSubmit {
            text: "trois".to_owned(),
            attachments: None,
        },
        Command::ToolRun {
            plugin_id: PluginId::new("jarvis.reminders"),
            tool: "reminders.done".to_owned(),
            arguments: json!({}),
            label: "Terminer".to_owned(),
        },
        Command::HistoryResume {
            session_id: recorded.clone(),
        },
        Command::HistoryDelete {
            session_id: recorded,
        },
        Command::HistoryDelete {
            session_id: open.clone(),
        },
        Command::ProfileSelect {
            profile: ModelProfileId::new("light"),
        },
    ] {
        assert_eq!(at_once(&orchestrator, command).await, refused());
    }
    assert!(!turn_started(&mut events), "no turn during the install");
    assert_eq!(
        orchestrator.session_id(),
        Some(open),
        "the conversation stays"
    );
    assert_eq!(orchestrator.active_profile(), profile);
    held.end().await;
}

#[tokio::test]
async fn an_interrupt_answers_at_once_and_the_install_goes_on() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events) = setup_engine(engine.clone());
    let first = orchestrator.submit(ask("un")).await.unwrap();
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &first).await;

    let held = install(&orchestrator).await;
    for command in [
        Command::TurnInterrupt { turn_id: first },
        Command::SpeechStop,
        // The end of Jarvis closes the conversation this way too.
        Command::ListenStop,
    ] {
        assert_eq!(
            at_once(&orchestrator, command).await,
            CommandOutcome::Accepted
        );
    }
    assert_eq!(orchestrator.session_id(), None, "the conversation closed");
    assert_eq!(
        orchestrator.submit(ask("deux")).await,
        Err(CommandError::UpdateInstalling),
        "no interrupt ends the install"
    );
    held.end().await;
}

#[tokio::test]
async fn an_interrupt_during_an_install_cuts_the_answer_still_sounding() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, voice) = setup_engine_with_voice(engine.clone(), true);
    let first = orchestrator.submit(ask("un")).await.unwrap();
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &first).await;

    let held = install(&orchestrator).await;
    let stops = voice.stops();
    let command = Command::TurnInterrupt { turn_id: first };
    assert_eq!(
        at_once(&orchestrator, command).await,
        CommandOutcome::Accepted
    );
    assert_eq!(voice.stops(), stops + 1, "the answer is cut");
    held.end().await;
}

#[tokio::test]
async fn a_spoken_request_during_an_install_is_told_and_a_stop_is_taken() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, voice) = setup_engine_with_voice(engine, true);
    let listener = orchestrator.listen().unwrap();
    wake(&orchestrator, &mut events).await;
    let held = install(&orchestrator).await;

    // The barge-in and the « stop » are handled before what follows them.
    voice.emit(VoiceEvent::BargeIn);
    voice.emit(said("stop", jarvis_protocol::Lang::Fr));
    voice.emit(VoiceEvent::Wake);
    voice.emit(said("quelle heure est-il", jarvis_protocol::Lang::Fr));
    let seen = until(&mut events, |envelope| {
        matches!(&envelope.event, Event::Notice { notice }
            if notice.text == "Jarvis se met à jour : redemande dans un instant.")
    })
    .await;
    assert!(
        !seen
            .iter()
            .any(|envelope| matches!(envelope.event, Event::TurnStarted { .. }))
    );
    held.end().await;
    listener.abort();
}

#[tokio::test]
async fn a_request_is_taken_again_once_the_install_ends_or_is_abandoned() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, mut events, voice) = setup_engine_with_voice(engine.clone(), true);

    // The work returns, as an install that failed does.
    install(&orchestrator).await.end().await;
    let first = orchestrator.submit(ask("un")).await.unwrap();
    engine.send(done(TurnStatus::Done));
    until_ended(&mut events, &first).await;

    let abandoned = install(&orchestrator).await;
    abandoned.task.abort();
    assert!(abandoned.task.await.unwrap_err().is_cancelled());
    let stops = voice.stops();
    orchestrator.submit(ask("deux")).await.unwrap();
    assert_eq!(voice.stops(), stops + 1, "the answer before is cut");
}

/// A model change asked by the assistant, still waiting when an install
/// starts, is given up, and a later one is applied.
#[tokio::test]
async fn an_install_gives_up_a_pending_model_change() {
    let hang = || Answer::Hang(fakes::text(&["Je passe au rapide.", " Un instant"]));
    let mut s = rig::setup(
        vec![
            rig::set("profile", "\"light\""),
            hang(),
            hang(),
            rig::set("profile", "\"light\""),
            fakes::says(&["C'est fait."]),
        ],
        settings(),
        "",
    )
    .await;
    let delta = |envelope: &EventEnvelope| matches!(envelope.event, Event::TurnDelta { .. });
    let first = s.orchestrator.submit(ask("Passe au rapide")).await.unwrap();
    until(&mut s.events, delta).await;
    // The switch now waits for the next request, published by hand to order
    // the two.
    s.bus.publish(
        Some(first),
        Event::TurnEnded {
            status: TurnStatus::Done,
            latency: LatencyStats::default(),
            error: None,
        },
    );
    let next = s.orchestrator.submit(ask("Et l'heure ?")).await.unwrap();
    until(&mut s.events, |envelope| {
        delta(envelope) && envelope.turn_id.as_ref() == Some(&next)
    })
    .await;

    // The interrupt holds the lock while the turn ends, so the install is
    // queued on it before the switch, which the turn's end wakes.
    let (release, released) = oneshot::channel::<()>();
    let interrupt = {
        let orchestrator = Arc::clone(&s.orchestrator);
        tokio::spawn(async move { orchestrator.interrupt(&next).await })
    };
    let installing = {
        let orchestrator = Arc::clone(&s.orchestrator);
        let work = Box::pin(async move { released.await.unwrap() });
        tokio::spawn(async move { orchestrator.between_turns(work).await })
    };
    interrupt.await.unwrap().unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(s.profiles.selected(), Vec::<ModelProfileId>::new());
    until(&mut s.events, |envelope| {
        matches!(&envelope.event, Event::Notice { notice }
            if notice.text == "Je n'ai pas pu changer de modèle.")
    })
    .await;
    release.send(()).unwrap();
    assert!(installing.await.unwrap(), "the work ran");

    s.orchestrator.submit(ask("Passe au rapide")).await.unwrap();
    let profiles = s.profiles.clone();
    eventually(|| profiles.selected() == [ModelProfileId::new("light")]).await;
}

/// What restarts the model server of its own accord runs under no answer but
/// the one that just ended, whose task may not be over yet.
#[tokio::test]
async fn a_restart_between_answers_never_runs_under_another_answer() {
    let engine = Arc::new(DrivenEngine::default());
    let (orchestrator, _events) = setup_engine(engine);
    let turn = orchestrator.submit(ask("raconte")).await.unwrap();

    let ran = Arc::new(AtomicUsize::new(0));
    let restart = || {
        let ran = Arc::clone(&ran);
        Box::new(move || {
            ran.fetch_add(1, Ordering::SeqCst);
        })
    };
    orchestrator
        .between_answers(Some(TurnId::new("earlier")), restart())
        .await;
    assert_eq!(ran.load(Ordering::SeqCst), 0, "a newer answer is under way");
    orchestrator.between_answers(Some(turn), restart()).await;
    assert_eq!(ran.load(Ordering::SeqCst), 1);
}
