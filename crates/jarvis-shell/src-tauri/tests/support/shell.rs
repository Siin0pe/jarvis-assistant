//! The shell's Jarvis for tests: a data folder with one profile, a voice
//! that never starts, and waits on the bus.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    dead_code,
    reason = "test support code shared by several test files, each using part of it"
)]

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use jarvis_protocol::mock::MockModelStore;
use jarvis_protocol::{Event, EventEnvelope, Lang, ModelHealth};
use jarvis_shell_lib::{Jarvis, NoUpdater, PluginSources};
use jarvis_storage::DataDir;
use jarvis_voice::{ListeningParts, SpeechParts, VoiceParts, VoiceStartError};
use tokio::sync::broadcast::Receiver;

use super::fake_llama::FakeLlama;

/// A data folder with `config.toml` naming one profile on a free port, its
/// model file, and a stand-in for the llama-server program.
pub(crate) struct Setup {
    _temp: tempfile::TempDir,
    pub(crate) data: DataDir,
    pub(crate) program: PathBuf,
}

/// `JARVIS_TEST_VOICE_FR_ID`, a French voice of `models.lock` for the run to
/// speak with: on a machine where the default voice is far slower than real
/// time, its synthesis starves the listening the test measures.
fn voice_setting() -> String {
    std::env::var("JARVIS_TEST_VOICE_FR_ID").map_or_else(
        |_unset| String::new(),
        |id| format!("[settings.voices]\nfr = {id:?}\n"),
    )
}

/// [`Setup`] with the first-launch journey done: Jarvis wakes at start.
pub(crate) fn setup() -> Setup {
    setup_at("done")
}

/// [`Setup`] with the first-launch journey where `journey` says
/// (`config.toml`'s `onboarding`: a step, or `done`).
pub(crate) fn setup_at(journey: &str) -> Setup {
    let temp = tempfile::tempdir().unwrap();
    let data = DataDir::new(temp.path().join("data"));
    data.create().unwrap();
    let port = super::port::free();
    fs::write(
        data.config_file(),
        format!(
            "onboarding = {journey:?}\n\
             [[profiles]]\nname = \"standard\"\nkind = \"standard\"\n\
             baseUrl = \"http://127.0.0.1:{port}\"\nmodel = \"model.gguf\"\n\
             ctxSize = 4096\nlocal = true\n{}",
            voice_setting()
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
pub(crate) struct NoVoiceModels;

impl VoiceParts for NoVoiceModels {
    fn speech(&self, _voices: &BTreeMap<Lang, String>) -> Result<SpeechParts, VoiceStartError> {
        Err(VoiceStartError::NoVoice(
            "the fake voice is not installed".to_owned(),
        ))
    }

    fn listening(
        &self,
        _recognition: jarvis_protocol::RecognitionModel,
    ) -> Result<ListeningParts, VoiceStartError> {
        Err(VoiceStartError::Manifest("the fake detector".to_owned()))
    }

    fn voices(&self) -> Result<Vec<jarvis_protocol::VoiceInfo>, VoiceStartError> {
        Ok(Vec::new())
    }
}

pub(crate) fn assemble(setup: &Setup) -> anyhow::Result<Jarvis> {
    assemble_with(setup, FakeLlama::default())
}

/// Jarvis over `llama`, with no voice and no plugin.
pub(crate) fn assemble_with(setup: &Setup, llama: FakeLlama) -> anyhow::Result<Jarvis> {
    assemble_plugins(setup, llama, &PluginSources::none())
}

/// Jarvis over `llama` and `plugins`, with no voice.
pub(crate) fn assemble_plugins(
    setup: &Setup,
    llama: FakeLlama,
    plugins: &PluginSources,
) -> anyhow::Result<Jarvis> {
    Jarvis::assemble(
        &setup.data,
        &setup.program,
        Arc::new(llama),
        Arc::new(NoVoiceModels),
        Arc::new(MockModelStore::installed()),
        plugins,
        Arc::new(NoUpdater),
    )
}

/// Waits until the bus publishes `health` for the model server: the
/// orchestrator, relaying the same updates, knows it too by then.
pub(crate) async fn until_health(events: &mut Receiver<EventEnvelope>, health: &ModelHealth) {
    until(events, |event| {
        matches!(event, Event::ModelHealth { health: h } if h == health).then_some(())
    })
    .await;
}

/// The first event `wanted` picks, within 10 s.
pub(crate) async fn until<T>(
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
