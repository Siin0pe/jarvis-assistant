//! The voice chain behind the core's `VoiceLink` port (JAR-110):
//! [`VoiceServiceClient`] speaks through the [`Speaker`] and listens through
//! the listening thread, both opened from [`VoiceParts`].
//!
//! ```text
//! core ── VoiceLink ──► VoiceServiceClient ──► Speaker ──► EchoTap ──► loudspeaker
//!   ▲                         │                    │ tts.*      │ EchoReference
//!   │                         │                    ▼            ▼
//!   │                         └─────────────► listening thread (microphone, echo
//!   │                                         canceller, detector, wake word,
//!   │                                         recognizer, echo filter)
//!   └──── voice events ◄── tts.started / tts.ended / voice.speech_start / voice.wake /
//!                          voice.final / voice.bargein / voice.health
//! ```
//!
//! The speaker's output goes through an [`EchoTap`], whose reference the
//! listening thread's [`EchoCanceller`](crate::EchoCanceller) removes from
//! the microphone (ADR-0036). The speaker's `tts.started` and `tts.ended`
//! and each sentence given to it also reach the listening thread, so its
//! echo filter tells Jarvis's voice from the user's (JAR-111).
//!
//! Nothing loads when it is built: [`VoiceServiceClient::start`] opens the
//! parts on a blocking thread, so the window never waits for the voices.
//! A part that fails is reported once as `voice.health` and leaves the rest
//! of Jarvis working: a request can always be typed.

mod config;
mod control;
mod events;
mod hearing;
mod listening;
mod ports;
mod system;

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    AudioDevice, CoreSettings, Lang, ListenState, TurnId, VoiceError, VoiceEvent, VoiceHealth,
    VoiceInfo, VoiceLevels, VoiceLink, VoiceMode,
};
use parking_lot::Mutex;
use tokio::sync::{mpsc, watch};

use crate::aec::{EchoReference, EchoTap};
use crate::clock::{Clock, SystemClock};
use crate::levels::Levels;
use crate::tts::{Speaker, SpeakerSettings, VoiceSwitch};
use crate::wake::{SharedSensitivity, WakeSensitivity};
use control::{Command, CommandSender, Wanted};
use listening::{Listening, Start};
pub use ports::{
    ListeningParts, LoadRecognizer, SpeechParts, VoiceParts, VoiceStartError, WakeWord,
};
pub use system::{OpenOutput, SystemVoice};

/// The voice chain, as the core's `VoiceLink`.
pub struct VoiceServiceClient {
    parts: Arc<dyn VoiceParts>,
    events: mpsc::UnboundedSender<VoiceEvent>,
    receiver: Mutex<Option<mpsc::UnboundedReceiver<VoiceEvent>>>,
    levels: Levels,
    /// The wake word's sensitivity (`CoreSettings::wake_threshold`), read
    /// by the listening thread at each score.
    sensitivity: SharedSensitivity,
    state: Arc<Mutex<State>>,
}

impl std::fmt::Debug for VoiceServiceClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceServiceClient")
            .field("speaking", &matches!(self.state.lock().speech, Some(Ok(_))))
            .finish_non_exhaustive()
    }
}

/// What runs. Commands that come before the start are kept and applied
/// once the parts are open.
struct State {
    /// `None` while starting; then the speaker, or why it did not start.
    speech: Option<Result<Arc<Speaker>, String>>,
    switch: Option<Arc<VoiceSwitch>>,
    listening: Option<Listening>,
    /// The listening thread's commands, from the moment its queue exists:
    /// what comes while it loads its recognizer waits there, in order, and
    /// the thread applies it before it opens the microphone (JAR-139).
    commands: Option<CommandSender>,
    mode: VoiceMode,
    listen: ListenState,
    /// The microphone, the voices and the echo canceller last asked for:
    /// by the start, or by a `configure`, which may come while the parts
    /// open.
    device: Option<String>,
    voices: BTreeMap<Lang, String>,
    echo_cancellation: bool,
    /// The language of the settings.
    lang: Lang,
    /// A `configure` came: its values win over the start's settings.
    configured: bool,
}

impl VoiceServiceClient {
    /// A voice chain on `parts`, not started.
    #[must_use]
    pub fn new(parts: Arc<dyn VoiceParts>) -> Self {
        #[expect(
            clippy::disallowed_methods,
            reason = "VoiceLink::take_events is unbounded on purpose (ADR-0029): the voice sends a few events per sentence and must never wait"
        )]
        let (events, receiver) = mpsc::unbounded_channel();
        Self {
            parts,
            events,
            receiver: Mutex::new(Some(receiver)),
            levels: Levels::new(),
            sensitivity: SharedSensitivity::new(WakeSensitivity::default()),
            state: Arc::new(Mutex::new(State {
                speech: None,
                switch: None,
                listening: None,
                commands: None,
                mode: VoiceMode::Listen,
                listen: ListenState::Idle,
                device: None,
                voices: BTreeMap::new(),
                echo_cancellation: true,
                lang: Lang::Fr,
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
                self.sensitivity.configure(settings);
                state.lang = settings.language;
                state.device.clone_from(&settings.input_device);
                state.voices.clone_from(&settings.voices);
                state.echo_cancellation = settings.echo_cancellation;
            }
        }
        let parts = Arc::clone(&self.parts);
        let state = Arc::clone(&self.state);
        let events = self.events.clone();
        let levels = self.levels.clone();
        let sensitivity = self.sensitivity.clone();
        let health = tokio::task::spawn_blocking(move || {
            open(parts.as_ref(), &state, &levels, sensitivity, events)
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
        events::send(&self.events, event);
    }

    fn speaker(&self) -> Result<Arc<Speaker>, VoiceError> {
        self.state.lock().speaker()
    }

    fn to_listening(&self, command: Command) {
        self.state.lock().send(command);
    }
}

impl State {
    /// Sends `command` to the listening thread, once its queue exists.
    fn send(&self, command: Command) {
        if let Some(commands) = &self.commands {
            commands.send(command);
        }
    }

    fn speaker(&self) -> Result<Arc<Speaker>, VoiceError> {
        match &self.speech {
            Some(Ok(speaker)) => Ok(Arc::clone(speaker)),
            Some(Err(reason)) => Err(VoiceError::Device(reason.clone())),
            None => Err(VoiceError::Device("the voice is starting".to_owned())),
        }
    }
}

/// Speech the echo canceller's reference holds before the listening thread
/// reads it: the longest sentence the speaker hands to the output at once,
/// proposed (JAR-111). The end of a longer one keeps its echo, and the text
/// filter is left to tell it.
const REFERENCE_BUFFER: std::time::Duration = std::time::Duration::from_secs(30);

/// Sends the listening thread what the core asked before its queue
/// existed, under the lock its commands take: none is lost.
fn catch_up(state: &State, wanted: &Wanted, commands: &CommandSender) {
    if state.mode != wanted.mode {
        commands.send(Command::Mode(state.mode));
    }
    if state.listen != wanted.listen {
        commands.send(Command::Listen(state.listen));
    }
    if state.device != wanted.device {
        commands.send(Command::Device(state.device.clone()));
    }
    if state.echo_cancellation != wanted.echo_cancellation {
        commands.send(Command::EchoCancellation(state.echo_cancellation));
    }
    if state.lang != wanted.lang {
        commands.send(Command::Language(state.lang));
    }
}

/// Opens the parts and records them in `state`. Blocking.
fn open(
    parts: &dyn VoiceParts,
    state: &Mutex<State>,
    levels: &Levels,
    sensitivity: SharedSensitivity,
    events: mpsc::UnboundedSender<VoiceEvent>,
) -> VoiceHealth {
    let (wanted, voices) = {
        let state = state.lock();
        let wanted = Wanted {
            device: state.device.clone(),
            mode: state.mode,
            listen: state.listen,
            echo_cancellation: state.echo_cancellation,
            lang: state.lang,
        };
        (wanted, state.voices.clone())
    };
    // One clock for the listening thread and its command wake (JAR-129).
    let clock: Arc<dyn Clock> = Arc::new(SystemClock::start());
    let commands = control::commands(Arc::clone(&clock));
    let speech = parts.speech(&voices).and_then(|speech| {
        let (reference, reader) = EchoReference::new(REFERENCE_BUFFER)
            .map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        let to_core = events.clone();
        let to_listening = commands.0.clone();
        let speaker = Speaker::start(
            speech.engine,
            Box::new(EchoTap::new(speech.output, reference)),
            &SpeakerSettings::default(),
            Arc::clone(&clock),
            move |event| {
                // The listening thread hears the voice start and stop: its
                // echo filter and the barge-in follow it.
                match &event {
                    VoiceEvent::TtsStarted { turn_id } => {
                        to_listening.send(Command::Sounds(turn_id.clone()));
                    }
                    VoiceEvent::TtsEnded { turn_id } => {
                        to_listening.send(Command::Silent(turn_id.clone()));
                    }
                    _ => {}
                }
                events::send(&to_core, event);
            },
        )
        .map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        Ok((speaker, speech.switch, reader))
    });
    let speech_health = speech.as_ref().err().map(VoiceStartError::health);
    let (speech, reference) = match speech {
        Ok((speaker, switch, reader)) => (Ok((speaker, switch)), Some(reader)),
        Err(error) => (Err(error), None),
    };
    // The voice speaks while the recognizer loads (JAR-139): a typed
    // request is answered aloud meanwhile.
    {
        let mut state = state.lock();
        catch_up(&state, &wanted, &commands.0);
        state.commands = Some(commands.0.clone());
        state.speech = Some(match speech {
            Ok((speaker, switch)) => {
                state.switch = switch.map(Arc::new);
                Ok(Arc::new(speaker))
            }
            Err(error) => {
                tracing::warn!(%error, "speech synthesis did not start");
                Err(error.to_string())
            }
        });
    }
    let listening = parts.listening(sensitivity).and_then(|listening| {
        Listening::start(
            listening,
            Start {
                wanted: wanted.clone(),
                speech_ready: speech_health.is_none(),
                reference,
                commands: commands.1,
                clock,
            },
            levels,
            events,
        )
    });
    let listening_health = match &listening {
        Ok((_, health)) => health.clone(),
        Err(error) => Some(error.health()),
    };

    let mut state = state.lock();
    match listening {
        Ok((listening, _)) => state.listening = Some(listening),
        Err(error) => {
            state.commands = None;
            tracing::warn!(%error, "listening did not start");
        }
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
        let speaker = {
            let state = self.state.lock();
            if state
                .switch
                .as_ref()
                .is_some_and(|switch| !switch.speaks(lang))
            {
                return Err(VoiceError::Synthesis(format!("no voice for {lang:?}")));
            }
            state.speaker()?
        };
        // Never waits: the speaker's queue takes the sentence at once.
        speaker
            .speak(text.clone(), turn_id.clone(), lang)
            .map_err(|error| VoiceError::Synthesis(error.to_string()))?;
        // Its echo may come back: the listening thread's filter knows it.
        self.to_listening(Command::Said {
            turn_id,
            text,
            lang,
        });
        Ok(())
    }

    async fn end_turn(&self, turn_id: TurnId) {
        self.to_listening(Command::TurnEnded(turn_id.clone()));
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
        state.send(Command::Mode(mode));
        Ok(())
    }

    async fn set_listen_state(&self, listen: ListenState) {
        let mut state = self.state.lock();
        state.listen = listen;
        state.send(Command::Listen(listen));
    }

    async fn push_to_talk(&self, pressed: bool) {
        self.to_listening(Command::PushToTalk(pressed));
    }

    /// Applies the voices, the microphone and the echo canceller of
    /// `settings`. A voice that loads is warmed up first, on a blocking
    /// thread.
    ///
    /// During the start, the values are kept and applied once the parts
    /// are open.
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        self.sensitivity.configure(settings);
        let switch = {
            let mut state = self.state.lock();
            if state.device != settings.input_device {
                state.device.clone_from(&settings.input_device);
                state.send(Command::Device(settings.input_device.clone()));
            }
            if state.echo_cancellation != settings.echo_cancellation {
                state.echo_cancellation = settings.echo_cancellation;
                state.send(Command::EchoCancellation(settings.echo_cancellation));
            }
            if state.lang != settings.language {
                state.lang = settings.language;
                state.send(Command::Language(settings.language));
            }
            state.voices.clone_from(&settings.voices);
            state.configured = true;
            state.switch.clone()
        };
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
        let Some(audio) = self.state.lock().listening.as_ref().map(Listening::audio) else {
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

    /// Read from the parts, before or after the start: listing needs no
    /// voice loaded. Off the async threads, as it reads the disk.
    async fn voices(&self) -> Result<Vec<VoiceInfo>, VoiceError> {
        let parts = Arc::clone(&self.parts);
        tokio::task::spawn_blocking(move || parts.voices())
            .await
            .map_err(|error| VoiceError::Models(format!("listing the voices panicked: {error}")))?
            .map_err(|error| VoiceError::Models(error.to_string()))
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
