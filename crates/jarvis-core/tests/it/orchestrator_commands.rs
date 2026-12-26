//! The orchestrator's commands (spec §6.7): `turn.submit`,
//! `turn.interrupt`, `speech.stop`, `voice.output`, `profile.list`,
//! `profile.select`, `hud.show`; any other command is given back. The listening
//! commands are tested in `orchestrator_listen.rs`.

use crate::support::fakes;
use crate::support::orchestrator as support;

use std::time::Duration;

use fakes::{Answer, FakeTools, profile, says, text};
use jarvis_protocol::mock::MockModelServer;
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, HudScreen, HudView, ModelHealth, ModelProfileId,
    ModelServer, NoticeLevel, TurnId, TurnStatus,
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
async fn turn_submit_is_refused_for_every_model_that_cannot_answer() {
    let mut s = setup(vec![says(&["ok"])], FakeTools::new(&[]), false);
    let server = MockModelServer::default();
    let _relay = s.orchestrator.relay_model_health(&server);
    next(&mut s.events).await; // model.health: stopped

    for health in [
        ModelHealth::Starting,
        ModelHealth::Downloading {
            file: "model.gguf".into(),
            done_bytes: jarvis_protocol::Bytes::new(1),
            total_bytes: Some(jarvis_protocol::Bytes::new(2)),
        },
        ModelHealth::Down {
            reason: "crashed".into(),
        },
        ModelHealth::Stopped,
    ] {
        server.set_health(health.clone());
        // A server that goes down also publishes a notice: skip it.
        let event = loop {
            let event = next(&mut s.events).await.event;
            if !matches!(event, Event::Notice { .. }) {
                break event;
            }
        };
        assert_eq!(event, Event::ModelHealth { health });
        assert_eq!(
            s.orchestrator
                .try_handle(Command::TurnSubmit { text: "x".into() })
                .await
                .unwrap(),
            CommandOutcome::Rejected {
                error: CommandError::ModelUnavailable
            }
        );
    }

    // A degraded model still answers.
    server.set_health(ModelHealth::Degraded {
        reason: "slow".into(),
    });
    next(&mut s.events).await;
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
async fn turn_interrupt_accepts_a_known_turn_and_refuses_an_unknown_one() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Il"]))],
        FakeTools::new(&[]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("x")).await.unwrap();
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
async fn voice_output_is_recorded_for_the_next_start() {
    let mut s = setup(Vec::new(), FakeTools::new(&[]), true);
    s.orchestrator
        .try_handle(Command::VoiceOutput { enabled: false })
        .await
        .unwrap();
    assert!(!s.orchestrator.voice_output());
    assert!(!s.settings.voice_output());

    s.orchestrator
        .try_handle(Command::VoiceOutput { enabled: true })
        .await
        .unwrap();
    assert!(s.orchestrator.voice_output());
    assert!(s.settings.voice_output());
    assert_eq!(s.settings.saves(), 2);
    for enabled in [false, true] {
        assert_eq!(
            next(&mut s.events).await.event,
            Event::VoiceOutput { enabled }
        );
        // The settings follow.
        let Event::SettingsChanged { settings } = next(&mut s.events).await.event else {
            panic!("no settings.changed");
        };
        assert_eq!(settings.voice_output, enabled);
    }
    assert_eq!(s.orchestrator.settings().revision, 2);
    assert!(
        s.events.try_recv().is_err(),
        "no notice: both were recorded"
    );
}

#[tokio::test]
async fn a_voice_output_not_recorded_still_applies_and_says_so() {
    let mut s = setup(Vec::new(), FakeTools::new(&[]), true);
    s.settings.fail_save(true);
    let outcome = s
        .orchestrator
        .try_handle(Command::VoiceOutput { enabled: false })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    // The voice is cut for this session all the same.
    assert!(!s.orchestrator.voice_output());
    assert_eq!(s.voice.stops(), 1);
    assert!(s.settings.voice_output(), "nothing was recorded");
    assert_eq!(
        next(&mut s.events).await.event,
        Event::VoiceOutput { enabled: false }
    );
    assert!(matches!(
        next(&mut s.events).await.event,
        Event::SettingsChanged { .. }
    ));
    let Event::Notice { notice } = next(&mut s.events).await.event else {
        panic!("no notice");
    };
    assert_eq!(notice.level, NoticeLevel::Warning);
    assert_eq!(notice.plugin_id, None);
    // The voice is off: the notice is only shown.
    assert!(!notice.spoken);
    assert_eq!(
        notice.text,
        "Ma voix est coupée, mais elle reviendra au prochain démarrage."
    );
}

#[tokio::test]
async fn a_slow_record_neither_delays_a_change_nor_outlives_it() {
    let mut s = setup(Vec::new(), FakeTools::new(&[]), false);
    let release = s.settings.hold_next_save();
    let first = tokio::spawn({
        let orchestrator = s.orchestrator.clone();
        async move { orchestrator.set_voice_output(true).await }
    });
    assert_eq!(
        next(&mut s.events).await.event,
        Event::VoiceOutput { enabled: true }
    );
    assert!(matches!(
        next(&mut s.events).await.event,
        Event::SettingsChanged { .. }
    ));
    // The record of `true` is held open, as on a slow disk. Cutting the
    // voice does not wait for it: the voice stops at once.
    let second = tokio::spawn({
        let orchestrator = s.orchestrator.clone();
        async move { orchestrator.set_voice_output(false).await }
    });
    assert_eq!(
        next(&mut s.events).await.event,
        Event::VoiceOutput { enabled: false }
    );
    let stopped = tokio::time::timeout(Duration::from_secs(5), async {
        while s.voice.stops() == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await;
    assert!(stopped.is_ok(), "the voice did not stop");
    assert!(!s.orchestrator.voice_output());

    // Once released, the file ends on the value in use, not on the slow
    // record's.
    drop(release);
    first.await.unwrap();
    second.await.unwrap();
    assert!(!s.settings.voice_output());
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
async fn profile_add_answers_profile_added_with_exceeds_card() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    s.profiles.set_exceeds_card(true);
    let outcome = s
        .orchestrator
        .try_handle(Command::ProfileAdd {
            path: "/home/me/gros.gguf".into(),
        })
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::ProfileAdded {
            profiles: vec![profile(), FakeProfiles::light()],
            active: ModelProfileId::new("standard"),
            exceeds_card: true,
        }
    );
}

#[tokio::test]
async fn profile_select_ends_the_turn_and_the_next_one_runs_on_the_new_profile() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Il"])), says(&["b"])],
        FakeTools::new(&[]),
        false,
    );
    let first = s.orchestrator.submit(ask("x")).await.unwrap();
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

    let second = s.orchestrator.submit(ask("y")).await.unwrap();
    until_ended(&mut s.events, &second).await;
    let models: Vec<String> = s.model.requests().into_iter().map(|r| r.model).collect();
    assert_eq!(models, ["standard", "light"]);
    assert_eq!(s.orchestrator.session().profile.as_str(), "light");
}

#[tokio::test]
async fn an_unknown_profile_is_refused_without_cutting_the_turn() {
    let mut s = setup(
        vec![Answer::Hang(text(&["Il"]))],
        FakeTools::new(&[]),
        false,
    );
    let turn_id = s.orchestrator.submit(ask("x")).await.unwrap();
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

/// A command another service owns, one the orchestrator never answers, is
/// given back untouched.
#[tokio::test]
async fn another_services_command_is_given_back() {
    let s = setup(Vec::new(), FakeTools::new(&[]), false);
    assert_eq!(
        s.orchestrator.try_handle(Command::PluginList).await,
        Err(Command::PluginList)
    );
}

#[tokio::test]
async fn hud_show_asks_the_hud_for_the_view_as_ui_show_does() {
    let mut s = setup(vec![], FakeTools::new(&[]), false);
    let outcome = s
        .orchestrator
        .try_handle(Command::HudShow {
            screen: HudScreen::Settings,
            page: Some("model".into()),
        })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    let shown = next(&mut s.events).await;
    assert_eq!(
        shown.event,
        Event::UiShow {
            view: HudView::Settings {
                page: Some("model".into())
            }
        }
    );
    // Not a turn's: the HUD follows it whatever the turn.
    assert_eq!(shown.turn_id, None);
}

#[tokio::test]
async fn hud_show_refuses_a_page_outside_the_settings_and_shows_nothing() {
    let mut s = setup(vec![], FakeTools::new(&[]), false);
    let outcome = s
        .orchestrator
        .try_handle(Command::HudShow {
            screen: HudScreen::Orb,
            page: Some("model".into()),
        })
        .await
        .unwrap();
    assert!(matches!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::InvalidArgument { .. }
        }
    ));
    assert!(s.events.try_recv().is_err(), "no ui.show");
}
