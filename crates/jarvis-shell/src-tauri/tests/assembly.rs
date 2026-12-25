//! Jarvis assembled by the shell: a typed request goes through the
//! real orchestrator, agent loop, model client and model server manager to
//! a fake llama-server, and its answer comes back on the bus. A missing
//! required service stops the start with a message that names it; a voice
//! that fails to start shows in `voice.health` and typing still works.

#![expect(
    clippy::unwrap_used,
    reason = "test code: a failed unwrap is a failed test"
)]

#[path = "support/fake_llama.rs"]
mod fake_llama;
#[path = "support/port.rs"]
mod port;
#[path = "support/shell.rs"]
mod shell;

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use fake_llama::{ANSWER, FakeLlama, HeldCard};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, CoreSettings, Event, GraphicsChoice, ModelHealth,
    OnboardingStep, TurnStatus, VoiceHealth, VoiceMode,
};
use jarvis_shell_lib::Jarvis;
use shell::{Setup, assemble_with, setup, setup_at, until, until_health};

/// What the fake model answers, in two stream chunks.
fn answer(_request: &str) -> Vec<String> {
    ANSWER.map(str::to_owned).to_vec()
}

fn assemble(setup: &Setup) -> anyhow::Result<Jarvis> {
    assemble_with(
        setup,
        FakeLlama {
            answer: Some(answer),
            ..FakeLlama::default()
        },
    )
}

/// The start error as shown to the user: every context, outermost first.
fn start_error(setup: &Setup) -> String {
    format!("{:#}", assemble(setup).unwrap_err())
}

#[tokio::test]
async fn a_first_start_records_the_profile_the_catalogue_seeded() {
    // No `[[profiles]]` in the file: the catalogue seeds `8gb` active
    // without writing it. The journey sends `profile.select` for that
    // profile even when the user changed nothing (ADR-0072 point 2), and
    // the choice must reach `config.toml`.
    let setup = setup();
    fs::write(setup.data.config_file(), "").unwrap();
    let jarvis = assemble(&setup).unwrap();

    let outcome = jarvis
        .handle(Command::ProfileSelect {
            profile: jarvis_protocol::ModelProfileId::new("8gb"),
        })
        .await
        .unwrap();

    assert!(matches!(outcome, CommandOutcome::Accepted), "{outcome:?}");
    let written = fs::read_to_string(setup.data.config_file()).unwrap();
    assert!(
        written.contains("activeProfile = \"8gb\""),
        "the choice did not reach config.toml: {written}"
    );
}

#[tokio::test]
async fn the_status_tells_an_open_journey_before_the_start() {
    // What a start with the computer opens is decided on it (ADR-0113).
    for (setup, open) in [(setup_at("welcome"), true), (setup(), false)] {
        let journey = assemble(&setup).unwrap().status().onboarding.unwrap();
        assert_eq!(journey.open, open);
    }
}

#[tokio::test]
async fn a_typed_request_gets_its_answer_end_to_end_while_the_voice_failed() {
    let setup = setup();
    let jarvis = assemble(&setup).unwrap();
    let mut events = jarvis.bus().subscribe();

    jarvis.start().await.unwrap();
    // The voice that failed says why, and the model starts all the same.
    let voice = until(&mut events, |event| {
        matches!(event, Event::VoiceHealth { .. }).then(|| event.clone())
    })
    .await;
    assert!(
        matches!(&voice, Event::VoiceHealth { health: VoiceHealth::Failed { reason } }
            if reason.contains("not installed")),
        "{voice:?}"
    );
    until_health(&mut events, &ModelHealth::Ready).await;

    let outcome = jarvis
        .orchestrator()
        .try_handle(Command::TurnSubmit {
            text: "Bonjour".to_owned(),
        })
        .await
        .unwrap();
    let CommandOutcome::TurnStarted { turn_id } = outcome else {
        panic!("turn not started: {outcome:?}");
    };

    let mut text = String::new();
    let ended = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let envelope = events.recv().await.unwrap();
            if envelope.turn_id.as_ref() != Some(&turn_id) {
                continue;
            }
            match envelope.event {
                Event::TurnDelta { text: delta } => text.push_str(&delta),
                Event::TurnEnded { status, error, .. } => break (status, error),
                _ => {}
            }
        }
    })
    .await
    .expect("the turn never ended");
    assert_eq!(ended, (TurnStatus::Done, None));
    assert_eq!(text, ANSWER.concat());

    jarvis.stop().await;
}

#[tokio::test]
async fn a_request_without_a_running_model_is_refused() {
    let setup = setup();
    let jarvis = assemble(&setup).unwrap();
    jarvis.start().await.unwrap();
    jarvis.stop().await;
    // The orchestrator's own state, never the first `Stopped` on the bus:
    // the relay also publishes the server's initial `Stopped` at start, and
    // a test that took it ran its request while the model still read ready.
    tokio::time::timeout(Duration::from_secs(10), async {
        while jarvis.status().model != ModelHealth::Stopped {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the orchestrator never saw the model stop");

    let outcome = jarvis
        .orchestrator()
        .try_handle(Command::TurnSubmit {
            text: "Bonjour".to_owned(),
        })
        .await
        .unwrap();
    assert_eq!(
        outcome,
        CommandOutcome::Rejected {
            error: CommandError::ModelUnavailable
        }
    );
}

#[tokio::test]
async fn the_voice_output_survives_a_restart() {
    let setup = setup();
    let jarvis = assemble(&setup).unwrap();
    // `config.toml` has no `voiceOutput` yet: the default speaks.
    assert!(jarvis.orchestrator().voice_output());

    let outcome = jarvis
        .orchestrator()
        .try_handle(Command::VoiceOutput { enabled: false })
        .await
        .unwrap();
    assert_eq!(outcome, CommandOutcome::Accepted);
    drop(jarvis);

    let restarted = assemble(&setup).unwrap();
    assert!(!restarted.orchestrator().voice_output());
    // The profile written by hand is kept beside it.
    let config = fs::read_to_string(setup.data.config_file()).unwrap();
    assert!(config.contains("voiceOutput = false"), "{config}");
    assert!(config.contains("name = \"standard\""), "{config}");

    restarted
        .orchestrator()
        .try_handle(Command::VoiceOutput { enabled: true })
        .await
        .unwrap();
    drop(restarted);
    assert!(assemble(&setup).unwrap().orchestrator().voice_output());
}

#[tokio::test]
async fn push_to_talk_recorded_is_the_mode_of_the_next_start() {
    let setup = setup();
    let first = assemble(&setup).unwrap();
    let settings = Box::new(CoreSettings {
        push_to_talk: true,
        ..first.orchestrator().settings()
    });
    let update = Command::SettingsUpdate { settings };
    assert_eq!(
        first.handle(update).await.unwrap(),
        CommandOutcome::Accepted
    );
    drop(first);

    let restarted = assemble(&setup).unwrap();
    let mut events = restarted.bus().subscribe();
    restarted.start().await.unwrap();
    // Told to the voice, not only read in the settings.
    let told = until(&mut events, |event| match event {
        Event::VoiceMode { mode } => Some(*mode),
        _ => None,
    })
    .await;
    assert_eq!(told, VoiceMode::Ptt);
    restarted.stop().await;
}

#[tokio::test]
async fn the_shortcuts_commands_reach_the_assembled_core() {
    // What a shortcut sends: the orchestrator owns them, and the
    // voice accepts them even when it did not start, so a press is never
    // refused.
    let setup = setup();
    let jarvis = assemble(&setup).unwrap();
    for command in [
        Command::ListenWake,
        Command::ListenPause,
        Command::ListenStop,
    ] {
        let outcome = jarvis.orchestrator().try_handle(command.clone()).await;
        assert_eq!(outcome, Ok(CommandOutcome::Accepted), "{command:?}");
    }
}

#[tokio::test]
async fn each_command_of_the_core_reaches_the_service_that_owns_it() {
    // `status`, then the orchestrator's, then the gate's; the shell's own
    // and those no service handles come back.
    let setup = setup();
    let jarvis = assemble(&setup).unwrap();
    let mut events = jarvis.bus().subscribe();
    jarvis.start().await.unwrap();
    until_health(&mut events, &ModelHealth::Ready).await;

    // `status` follows the bus: the model's state reaches it.
    let status = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match jarvis.handle(Command::Status).await {
                Ok(CommandOutcome::Status { core }) if core.model == ModelHealth::Ready => {
                    break core;
                }
                Ok(CommandOutcome::Status { .. }) => {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                other => panic!("{other:?}"),
            }
        }
    })
    .await
    .expect("status never saw the model ready");
    assert_eq!(status.profile.as_str(), "standard");
    assert!(
        matches!(&status.voice, Some(VoiceHealth::Failed { .. })),
        "{:?}",
        status.voice
    );

    let outcome = jarvis.handle(Command::ProfileList).await;
    assert!(
        matches!(&outcome, Ok(CommandOutcome::Profiles { active, .. }) if active.as_str() == "standard"),
        "{outcome:?}"
    );
    let outcome = jarvis.handle(Command::PermissionSettings).await;
    assert!(
        matches!(outcome, Ok(CommandOutcome::PermissionSettings { .. })),
        "{outcome:?}"
    );
    let outcome = jarvis.handle(Command::PluginList).await;
    assert_eq!(
        outcome,
        Ok(CommandOutcome::Plugins {
            plugins: Vec::new()
        })
    );
    // The shell's own, which the core gives back.
    assert_eq!(
        jarvis.handle(Command::ShortcutList).await,
        Err(Command::ShortcutList)
    );
    jarvis.stop().await;
}

#[test]
fn a_missing_llama_server_is_named() {
    let setup = setup();
    fs::remove_file(&setup.program).unwrap();
    let error = start_error(&setup);
    assert!(
        error.contains("model server: llama-server not found"),
        "{error}"
    );
    assert!(error.contains("JARVIS_LLAMA_SERVER"), "{error}");
}

#[test]
fn a_config_without_a_profile_gets_the_catalogue_with_the_default_size_active() {
    // A first start (ADR-0071): the model of the 8 GB profile is
    // not installed yet, which does not stop the assembly.
    let setup = setup();
    fs::write(setup.data.config_file(), "").unwrap();
    let jarvis = assemble(&setup).unwrap();
    assert_eq!(jarvis.status().profile.as_str(), "8gb");
}

#[tokio::test]
async fn a_retired_profile_is_listed_only_for_the_user_who_recorded_it() {
    // `12gb` and `16gb-qwen4` left the offer (ADR-0123): a first start
    // lists neither, a file that records one still lists it, active, in the
    // settings' profiles and in the journey's models.
    for (config, retired, listed) in [
        ("", "12gb", false),
        ("activeProfile = \"16gb\"\n", "16gb-qwen4", false),
        ("activeProfile = \"12gb\"\n", "12gb", true),
        ("activeProfile = \"16gb-qwen4\"\n", "16gb-qwen4", true),
    ] {
        let setup = setup();
        fs::write(setup.data.config_file(), config).unwrap();
        let jarvis = assemble(&setup).unwrap();

        let outcome = jarvis.handle(Command::ProfileList).await.unwrap();
        let CommandOutcome::Profiles { profiles, active } = outcome else {
            panic!("{outcome:?}");
        };
        let in_profiles = profiles
            .iter()
            .any(|profile| profile.name.as_str() == retired);
        let models = jarvis.status().onboarding.unwrap().models;
        let in_models = models.iter().any(|model| model.profile.as_str() == retired);

        assert_eq!(in_profiles, listed, "{config:?}: profiles");
        assert_eq!(in_models, listed, "{config:?}: models");
        assert_eq!(active.as_str() == retired, listed, "{config:?}: active");
    }
}

#[tokio::test]
async fn a_default_profile_of_the_catalogue_is_not_taken_for_a_choice() {
    // A first start (ADR-0072 point 2): the catalogue's 8 GB profile is
    // active, but `activeProfile` is not in the file, so the journey does
    // not leave its model step, and nothing writes the default.
    let setup = setup();
    fs::write(setup.data.config_file(), "").unwrap();
    let jarvis = assemble(&setup).unwrap();
    assert_eq!(jarvis.status().profile.as_str(), "8gb");

    for step in [
        OnboardingStep::Welcome,
        OnboardingStep::Machine,
        OnboardingStep::Model,
    ] {
        let moved = jarvis.handle(Command::OnboardingGo { step }).await.unwrap();
        assert!(
            matches!(moved, CommandOutcome::Onboarding { .. }),
            "{moved:?}"
        );
    }
    let refused = jarvis
        .handle(Command::OnboardingGo {
            step: OnboardingStep::Voice,
        })
        .await
        .unwrap();
    assert!(
        matches!(
            &refused,
            CommandOutcome::Rejected {
                error: CommandError::OnboardingRefused { step, .. }
            } if *step == OnboardingStep::Voice
        ),
        "{refused:?}"
    );
    let written = fs::read_to_string(setup.data.config_file()).unwrap();
    assert!(!written.contains("activeProfile"), "{written}");
}

#[test]
fn a_missing_model_file_is_named() {
    let setup = setup();
    fs::remove_file(setup.data.models_dir().join("model.gguf")).unwrap();
    let error = start_error(&setup);
    assert!(error.starts_with("model profile standard:"), "{error}");
    assert!(error.contains("model.gguf"), "{error}");
}

#[test]
fn an_unreadable_config_is_named() {
    let setup = setup();
    fs::write(setup.data.config_file(), "noSuchKey = 1\n").unwrap();
    let error = start_error(&setup);
    assert!(error.starts_with("configuration: cannot read"), "{error}");
    assert!(error.contains("config.toml"), "{error}");
}

#[test]
fn unreadable_permissions_are_named() {
    let setup = setup();
    fs::write(setup.data.permissions_file(), "revision = \"never\"\n").unwrap();
    let error = start_error(&setup);
    assert!(error.starts_with("permissions: cannot read"), "{error}");
    assert!(error.contains("permissions.toml"), "{error}");
}

#[test]
fn an_unopenable_database_is_named() {
    let setup = setup();
    // A folder where the database file should be.
    fs::create_dir(setup.data.database_file()).unwrap();
    let error = start_error(&setup);
    assert!(
        error.starts_with("history database: cannot open"),
        "{error}"
    );
}

#[tokio::test]
async fn a_card_chosen_while_the_machine_is_read_is_the_first_launchs() {
    let setup = setup();
    let card = Arc::new(HeldCard::default());
    let llama = FakeLlama {
        card: Some(Arc::clone(&card)),
        ..FakeLlama::default()
    };
    let launched = Arc::clone(&llama.launched);
    let jarvis = Arc::new(assemble_with(&setup, llama).unwrap());
    let starting = tokio::spawn({
        let jarvis = Arc::clone(&jarvis);
        async move { jarvis.start().await }
    });
    // The HUD is up already: llama-server is still listing the cards.
    card.asked.notified().await;
    let mut settings = jarvis.status().settings;
    settings.graphics = GraphicsChoice::Processor;
    jarvis
        .handle(Command::SettingsUpdate {
            settings: Box::new(settings),
        })
        .await
        .unwrap();
    card.given.notify_one();
    starting.await.unwrap().unwrap();

    let args = launched.lock().clone();
    let device = args.iter().position(|arg| arg == "--device").unwrap();
    assert_eq!(args[device + 1], "none", "{args:?}");
    jarvis.stop().await;
}
