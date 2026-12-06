//! Jarvis assembled by the shell (JAR-62): a typed request goes through the
//! real orchestrator, agent loop, model client and model server manager to
//! a fake llama-server, and its answer comes back on the bus. A missing
//! required service stops the start with a message that names it; a voice
//! that fails to start shows in `voice.health` and typing still works.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code: a failed unwrap is a failed test"
)]

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use jarvis_model::{LaunchSpec, Launcher, ProcessExit, ServerProcess};
use jarvis_protocol::{
    Command, CommandError, CommandOutcome, Event, EventEnvelope, Lang, ModelHealth, TurnStatus,
    VoiceHealth,
};
use jarvis_shell_lib::Jarvis;
use jarvis_storage::DataDir;
use jarvis_voice::{ListeningParts, SharedSensitivity, SpeechParts, VoiceParts, VoiceStartError};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::broadcast::Receiver;
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// What the fake model answers, in two stream chunks.
const ANSWER: [&str; 2] = ["Bonjour, ", "je suis Jarvis."];

/// A fake llama-server: it answers `/health` and streams [`ANSWER`] on
/// `/v1/chat/completions`, on the port of the profile. The manager checks
/// that port is free before launching (ADR-0013), so the test cannot hold
/// it meanwhile, as llama-server cannot either.
#[derive(Debug)]
struct FakeLlama;

#[async_trait]
impl Launcher for FakeLlama {
    async fn launch(&self, spec: &LaunchSpec) -> io::Result<Box<dyn ServerProcess>> {
        let listener = TcpListener::bind(("127.0.0.1", spec.port)).await?;
        let server = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(answer(stream));
            }
        });
        let (exit, exited) = watch::channel(false);
        Ok(Box::new(FakeProcess {
            server: Some(server),
            exit,
            exited,
        }))
    }
}

/// Reads one request, then answers it and closes the connection.
async fn answer(stream: tokio::net::TcpStream) {
    let mut stream = BufReader::new(stream);
    let mut request_line = String::new();
    stream.read_line(&mut request_line).await.unwrap();
    let mut length = 0;
    loop {
        let mut header = String::new();
        stream.read_line(&mut header).await.unwrap();
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    stream.read_exact(&mut body).await.unwrap();

    let response = if request_line.starts_with("POST /v1/chat/completions") {
        let mut events = String::new();
        for text in ANSWER {
            let chunk = serde_json::json!({
                "choices": [{ "index": 0, "delta": { "content": text }, "finish_reason": null }]
            });
            events.extend(["data: ", &chunk.to_string(), "\n\n"]);
        }
        let end = serde_json::json!({
            "choices": [{ "index": 0, "delta": {}, "finish_reason": "stop" }]
        });
        events.extend(["data: ", &end.to_string(), "\n\ndata: [DONE]\n\n"]);
        format!(
            "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n{events}"
        )
    } else {
        "HTTP/1.1 200 OK\r\ncontent-length: 15\r\nconnection: close\r\n\r\n{\"status\":\"ok\"}"
            .to_owned()
    };
    stream.write_all(response.as_bytes()).await.unwrap();
}

#[derive(Debug)]
struct FakeProcess {
    server: Option<JoinHandle<()>>,
    exit: watch::Sender<bool>,
    exited: watch::Receiver<bool>,
}

#[async_trait]
impl ServerProcess for FakeProcess {
    /// Cancel safe: a `watch` change can be awaited again after a drop.
    async fn wait(&mut self) -> ProcessExit {
        while !*self.exited.borrow_and_update() {
            if self.exited.changed().await.is_err() {
                break;
            }
        }
        ProcessExit {
            status: "exit code: 0".to_owned(),
            last_error_line: None,
        }
    }

    async fn kill(&mut self) -> io::Result<()> {
        if let Some(server) = self.server.take() {
            server.abort();
        }
        self.exit.send_replace(true);
        Ok(())
    }
}

/// A data folder with `config.toml` naming one profile on a free port, its
/// model file, and a stand-in for the llama-server program.
struct Setup {
    _temp: tempfile::TempDir,
    data: DataDir,
    program: PathBuf,
}

fn setup() -> Setup {
    let temp = tempfile::tempdir().unwrap();
    let data = DataDir::new(temp.path().join("data"));
    data.create().unwrap();
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    fs::write(
        data.config_file(),
        format!(
            "[[profiles]]\nname = \"standard\"\nkind = \"standard\"\n\
             baseUrl = \"http://127.0.0.1:{port}\"\nmodel = \"model.gguf\"\n\
             ctxSize = 4096\nlocal = true\n"
        ),
    )
    .unwrap();
    fs::write(data.models_dir().join("model.gguf"), "").unwrap();
    let program = temp.path().join("llama-server.exe");
    fs::write(&program, "").unwrap();
    Setup {
        _temp: temp,
        data,
        program,
    }
}

/// A voice whose models are not installed: it never starts. CI machines
/// have no sound device, so every test runs with it.
#[derive(Debug)]
struct NoVoiceModels;

impl VoiceParts for NoVoiceModels {
    fn speech(&self, _voices: &BTreeMap<Lang, String>) -> Result<SpeechParts, VoiceStartError> {
        Err(VoiceStartError::NoVoice(
            "the fake voice is not installed".to_owned(),
        ))
    }

    fn listening(
        &self,
        _sensitivity: SharedSensitivity,
    ) -> Result<ListeningParts, VoiceStartError> {
        Err(VoiceStartError::Manifest("the fake detector".to_owned()))
    }
}

fn assemble(setup: &Setup) -> anyhow::Result<Jarvis> {
    Jarvis::assemble(
        &setup.data,
        &setup.program,
        Arc::new(FakeLlama),
        Arc::new(NoVoiceModels),
    )
}

/// The start error as shown to the user: every context, outermost first.
fn start_error(setup: &Setup) -> String {
    format!("{:#}", assemble(setup).unwrap_err())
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
    let mut events = jarvis.bus().subscribe();
    jarvis.start().await.unwrap();
    jarvis.stop().await;
    until_health(&mut events, &ModelHealth::Stopped).await;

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
async fn the_shortcuts_commands_reach_the_assembled_core() {
    // What a shortcut sends (JAR-108): the orchestrator owns them, and the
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
fn a_config_without_a_profile_is_named() {
    let setup = setup();
    fs::write(setup.data.config_file(), "").unwrap();
    let error = start_error(&setup);
    assert!(error.starts_with("model profile:"), "{error}");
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
    fs::write(setup.data.permissions_file(), "validation = \"never\"\n").unwrap();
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

/// Waits until the bus publishes `health` for the model server: the
/// orchestrator, relaying the same updates, knows it too by then.
async fn until_health(events: &mut Receiver<EventEnvelope>, health: &ModelHealth) {
    until(events, |event| {
        matches!(event, Event::ModelHealth { health: h } if h == health).then_some(())
    })
    .await;
}

/// The first event `wanted` picks, within 10 s.
async fn until<T>(
    events: &mut Receiver<EventEnvelope>,
    mut wanted: impl FnMut(&Event) -> Option<T>,
) -> T {
    tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let envelope = events.recv().await.unwrap();
            if let Some(found) = wanted(&envelope.event) {
                break found;
            }
        }
    })
    .await
    .expect("the event never came")
}
