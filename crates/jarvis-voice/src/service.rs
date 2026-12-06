//! The voice chain behind the core's `VoiceLink` port (JAR-110):
//! [`VoiceServiceClient`] speaks through the [`Speaker`] and listens through
//! the listening thread, both opened from [`VoiceParts`].
//!
//! ```text
//! core ── VoiceLink ──► VoiceServiceClient ──► Speaker (synthesis, playback threads)
//!   ▲                         │            └─► listening thread (microphone, detector)
//!   └──── voice events ◄──────┘  tts.started / tts.ended / voice.speech_start / voice.health
//! ```
//!
//! Nothing loads when it is built: [`VoiceServiceClient::start`] opens the
//! parts on a blocking thread, so the window never waits for the voices.
//! A part that fails is reported once as `voice.health` and leaves the rest
//! of Jarvis working: a request can always be typed.

mod listening;
mod ports;
mod system;

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    AudioDevice, CoreSettings, Lang, ListenState, TurnId, VoiceError, VoiceEvent, VoiceHealth,
    VoiceLevels, VoiceLink, VoiceMode,
};
use parking_lot::Mutex;
use tokio::sync::{mpsc, watch};

use crate::capture::{AudioBackend, CaptureError};
use crate::levels::Levels;
use crate::tts::{Speaker, SpeakerSettings, VoiceSwitch};
use listening::{Command, Listening, Wanted};
pub use ports::{Heard, ListeningParts, SpeechParts, Transcriber, VoiceParts, VoiceStartError};
pub use system::SystemVoice;

/// The voice chain, as the core's `VoiceLink`.
pub struct VoiceServiceClient {
    parts: Arc<dyn VoiceParts>,
    events: mpsc::UnboundedSender<VoiceEvent>,
    receiver: Mutex<Option<mpsc::UnboundedReceiver<VoiceEvent>>>,
    levels: Levels,
    state: Arc<Mutex<State>>,
}

impl std::fmt::Debug for VoiceServiceClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceServiceClient")
            .field("state", &self.state.lock().stage)
            .finish_non_exhaustive()
    }
}

/// Where the start is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// [`VoiceServiceClient::start`] was not called yet, or runs.
    Starting,
    /// Started; the parts that failed are `None`.
    Started,
}

/// What runs. Commands that come before the start are kept and applied
/// once the parts are open.
struct State {
    stage: Stage,
    speaker: Option<Arc<Speaker>>,
    switch: Option<Arc<VoiceSwitch>>,
    listening: Option<Listening>,
    /// The microphones, once the listening chain opened.
    audio: Option<Arc<dyn AudioBackend>>,
    /// Why the speech chain did not start, for `speak`.
    speech_failure: Option<String>,
    mode: VoiceMode,
    listen: ListenState,
    /// The microphone and the voices last asked for: by the start, or by a
    /// `configure`, which may come while the parts open.
    device: Option<String>,
    voices: BTreeMap<Lang, String>,
    /// A `configure` came: its values win over the start's settings.
    configured: bool,
}

impl VoiceServiceClient {
    /// A voice chain on `parts`, not started.
    #[must_use]
    pub fn new(parts: Arc<dyn VoiceParts>) -> Self {
        #[allow(
            clippy::disallowed_methods,
            reason = "VoiceLink::take_events is unbounded on purpose (ADR-0029): the voice sends a few events per sentence and must never wait"
        )]
        let (events, receiver) = mpsc::unbounded_channel();
        Self {
            parts,
            events,
            receiver: Mutex::new(Some(receiver)),
            levels: Levels::new(),
            state: Arc::new(Mutex::new(State {
                stage: Stage::Starting,
                speaker: None,
                switch: None,
                listening: None,
                audio: None,
                speech_failure: None,
                mode: VoiceMode::Listen,
                listen: ListenState::Idle,
                device: None,
                voices: BTreeMap::new(),
                configured: false,
            })),
        }
    }

    /// Opens the speech chain, then the listening chain, with `settings`,
    /// on a blocking thread, and sends one `voice.health`: `ready`,
    /// `no_device` when only the microphone is missing, or `failed` with
    /// the first reason. Returns that health. Call it once, inside the
    /// async runtime.
    pub async fn start(&self, settings: &CoreSettings) -> VoiceHealth {
        {
            let mut state = self.state.lock();
            if !state.configured {
                state.device.clone_from(&settings.input_device);
                state.voices.clone_from(&settings.voices);
            }
        }
        let parts = Arc::clone(&self.parts);
        let state = Arc::clone(&self.state);
        let events = self.events.clone();
        let levels = self.levels.clone();
        let settings = settings.clone();
        let health = tokio::task::spawn_blocking(move || {
            open(parts.as_ref(), &settings, &state, &levels, events)
        })
        .await
        .unwrap_or_else(|error| VoiceHealth::Failed {
            reason: format!("the voice start panicked: {error}"),
        });
        match &health {
            VoiceHealth::Ready => tracing::info!("voice ready"),
            VoiceHealth::NoDevice => tracing::warn!("voice without a microphone"),
            VoiceHealth::Failed { reason } => tracing::warn!(%reason, "voice off"),
        }
        self.send(VoiceEvent::Health {
            health: health.clone(),
        });
        health
    }

    fn send(&self, event: VoiceEvent) {
        if self.events.send(event).is_err() {
            tracing::debug!("voice event dropped: the core no longer listens");
        }
    }

    fn speaker(&self) -> Result<Arc<Speaker>, VoiceError> {
        let state = self.state.lock();
        if let Some(speaker) = &state.speaker {
            return Ok(Arc::clone(speaker));
        }
        Err(VoiceError::Device(
            match (&state.stage, &state.speech_failure) {
                (Stage::Starting, _) => "the voice is starting".to_owned(),
                (Stage::Started, Some(reason)) => reason.clone(),
                (Stage::Started, None) => "the voice did not start".to_owned(),
            },
        ))
    }

    fn to_listening(&self, command: Command) {
        if let Some(listening) = &self.state.lock().listening {
            listening.send(command);
        }
    }
}

/// Opens the parts and records them in `state`. Blocking.
fn open(
    parts: &dyn VoiceParts,
    settings: &CoreSettings,
    state: &Mutex<State>,
    levels: &Levels,
    events: mpsc::UnboundedSender<VoiceEvent>,
) -> VoiceHealth {
    let (wanted, voices) = {
        let state = state.lock();
        let wanted = Wanted {
            device: state.device.clone(),
            mode: state.mode,
            listen: state.listen,
        };
        (wanted, state.voices.clone())
    };
    let mut asked = settings.clone();
    asked.voices.clone_from(&voices);
    let speech = parts.speech(&asked).and_then(|speech| {
        let to_core = events.clone();
        let speaker = Speaker::start(
            speech.engine,
            speech.output,
            &SpeakerSettings::default(),
            move |event| {
                if to_core.send(event).is_err() {
                    tracing::debug!("voice event dropped: the core no longer listens");
                }
            },
        )
        .map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        Ok((speaker, speech.switch))
    });
    let speech_health = speech.as_ref().err().map(VoiceStartError::health);
    let listening = parts.listening().and_then(|listening| {
        let audio = Arc::clone(&listening.audio);
        Listening::start(
            listening,
            wanted.clone(),
            speech_health.is_none(),
            levels,
            events,
        )
        .map(|(running, missing)| (running, audio, missing))
    });
    let listening_health = match &listening {
        Ok((_, _, missing)) => missing.as_ref().map(CaptureError::health),
        Err(error) => Some(error.health()),
    };

    let mut state = state.lock();
    state.stage = Stage::Started;
    match speech {
        Ok((speaker, switch)) => {
            state.speaker = Some(Arc::new(speaker));
            state.switch = switch.map(Arc::new);
        }
        Err(error) => {
            tracing::warn!(%error, "speech synthesis did not start");
            state.speech_failure = Some(error.to_string());
        }
    }
    match listening {
        Ok((listening, audio, _)) => {
            // What the core asked while the parts opened, under the lock
            // its commands take: none is lost.
            if state.mode != wanted.mode {
                listening.send(Command::Mode(state.mode));
            }
            if state.listen != wanted.listen {
                listening.send(Command::Listen(state.listen));
            }
            if state.device != wanted.device {
                listening.send(Command::Device(state.device.clone()));
            }
            state.listening = Some(listening);
            state.audio = Some(audio);
        }
        Err(error) => tracing::warn!(%error, "listening did not start"),
    }
    let switch = state.switch.clone().filter(|_| state.voices != voices);
    let voices = state.voices.clone();
    drop(state);
    // Voices chosen while these loaded: loaded now, on this blocking thread.
    if let Some(switch) = switch
        && let Err(error) = switch.select(&voices)
    {
        tracing::warn!(%error, "the voices chosen during the start were refused");
    }
    speech_health
        .or(listening_health)
        .unwrap_or(VoiceHealth::Ready)
}

#[async_trait]
impl VoiceLink for VoiceServiceClient {
    /// Refuses a language without a voice at once (ADR-0035): the core
    /// then shows the rest of the turn, with one warning, instead of the
    /// synthesis thread failing on every sentence.
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        if let Some(switch) = self.state.lock().switch.as_ref()
            && !switch.selected().contains_key(&lang)
        {
            return Err(VoiceError::Synthesis(format!("no voice for {lang:?}")));
        }
        // Never waits: the speaker's queue takes the sentence at once.
        self.speaker()?
            .speak(text, turn_id, lang)
            .map_err(|error| VoiceError::Synthesis(error.to_string()))
    }

    async fn end_turn(&self, turn_id: TurnId) {
        if let Ok(speaker) = self.speaker()
            && let Err(error) = speaker.end_turn(turn_id)
        {
            tracing::warn!(%error, "cannot end the spoken turn");
        }
    }

    async fn stop(&self) {
        if let Ok(speaker) = self.speaker() {
            speaker.stop();
        }
    }

    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        let mut state = self.state.lock();
        state.mode = mode;
        if let Some(listening) = &state.listening {
            listening.send(Command::Mode(mode));
        }
        Ok(())
    }

    async fn set_listen_state(&self, listen: ListenState) {
        let mut state = self.state.lock();
        state.listen = listen;
        if let Some(listening) = &state.listening {
            listening.send(Command::Listen(listen));
        }
    }

    async fn push_to_talk(&self, pressed: bool) {
        self.to_listening(Command::PushToTalk(pressed));
    }

    /// Applies the voices and the microphone of `settings`. A voice that
    /// loads is warmed up first, on a blocking thread.
    ///
    /// During the start, the values are kept and applied once the parts
    /// are open.
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        let (switch, device_changed) = {
            let mut state = self.state.lock();
            let changed = state.device != settings.input_device;
            state.device.clone_from(&settings.input_device);
            state.voices.clone_from(&settings.voices);
            state.configured = true;
            (state.switch.clone(), changed)
        };
        if device_changed {
            self.to_listening(Command::Device(settings.input_device.clone()));
        }
        let Some(switch) = switch else {
            return Ok(());
        };
        let choices = settings.voices.clone();
        tokio::task::spawn_blocking(move || switch.select(&choices))
            .await
            .map_err(|error| VoiceError::Synthesis(format!("voice change panicked: {error}")))?
            .map_err(|error| VoiceError::Synthesis(error.to_string()))
    }

    async fn input_devices(&self) -> Vec<AudioDevice> {
        let Some(audio) = self.state.lock().audio.clone() else {
            return Vec::new();
        };
        // Listing asks the audio system: off the async threads.
        let listed = tokio::task::spawn_blocking(move || audio.input_devices()).await;
        match listed {
            Ok(Ok(devices)) => devices,
            Ok(Err(error)) => {
                tracing::warn!(%error, "cannot list the microphones");
                Vec::new()
            }
            Err(error) => {
                tracing::warn!(%error, "listing the microphones panicked");
                Vec::new()
            }
        }
    }

    async fn report_levels(&self, enabled: bool) {
        self.levels.set_reported(enabled);
    }

    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.levels.subscribe()
    }

    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.receiver.lock().take()
    }
}
