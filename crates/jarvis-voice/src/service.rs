//! The voice chain behind the core's `VoiceLink` port:
//! [`VoiceServiceClient`] speaks through the [`Speaker`](crate::Speaker) and listens through
//! the listening thread, both opened from [`VoiceParts`].
//!
//! ```text
//! core ── VoiceLink ──► VoiceServiceClient ──► Speaker ──► EchoTap ──► loudspeaker
//!   ▲                         │                    │ tts.*      │ EchoReference
//!   │                         │                    ▼            ▼
//!   │                         └─────────────► listening thread (microphone, echo
//!   │                                         canceller, detector, recognizer,
//!   │                                         echo filter)
//!   └──── voice events ◄── tts.started / tts.ended / voice.speech_start / voice.wake /
//!                          voice.final / voice.bargein / voice.health
//! ```
//!
//! The speaker's output goes through an [`EchoTap`](crate::EchoTap), whose reference the
//! listening thread's [`EchoCanceller`](crate::EchoCanceller) removes from
//! the microphone (ADR-0036). The speaker's `tts.started` and `tts.ended`
//! and each sentence given to it also reach the listening thread, so its
//! echo filter tells Jarvis's voice from the user's.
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
mod offline;
mod open;
mod ports;
mod probe;
mod system;

use std::collections::BTreeMap;
use std::sync::Arc;

use async_trait::async_trait;
use jarvis_protocol::{
    AudioDevice, CoreSettings, Lang, ListenState, RecognitionModel, TurnId, VoiceError, VoiceEvent,
    VoiceHealth, VoiceInfo, VoiceLevels, VoiceLink, VoiceMode,
};
use parking_lot::Mutex;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;

use crate::aec::ReferenceReader;
use crate::capture::GatedMicrophones;
use crate::levels::Levels;
use crate::reading::spoken;
use crate::tts::{Speaker, VoiceSwitch};
use control::{Command, CommandSender, Key};
use listening::Listening;
pub use offline::{Listen, OfflineListening};
pub use ports::{ListeningParts, LoadRecognizer, SpeechParts, VoiceParts, VoiceStartError};
use probe::Probe;
pub use system::{OpenOutput, SystemVoice};

/// The voice chain, as the core's `VoiceLink`.
pub struct VoiceServiceClient {
    parts: Arc<dyn VoiceParts>,
    events: mpsc::UnboundedSender<VoiceEvent>,
    receiver: Mutex<Option<mpsc::UnboundedReceiver<VoiceEvent>>>,
    levels: Levels,
    state: Arc<Mutex<State>>,
    /// Held while parts open: the start, and the listening thread opened
    /// once its models are installed, never at once.
    opening: Arc<tokio::sync::Mutex<()>>,
    /// The listening thread's opening under way once its models were
    /// installed, owned here.
    reopening: Mutex<Option<tokio::task::JoinHandle<()>>>,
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
    /// the thread applies it before it opens the microphone.
    commands: Option<CommandSender>,
    mode: VoiceMode,
    listen: ListenState,
    key: Key,
    /// The microphone, the voices and the echo canceller last asked for:
    /// by the start, or by a `configure`, which may come while the parts
    /// open.
    device: Option<String>,
    voices: BTreeMap<Lang, String>,
    echo_cancellation: bool,
    /// `CoreSettings::wake_word`: Jarvis's name wakes him.
    wake_word: bool,
    /// The language of the settings.
    lang: Lang,
    /// `CoreSettings::recognition_model`: the model the recognizer reads
    /// once it is installed.
    recognition: RecognitionModel,
    /// A `configure` came: its values win over the start's settings.
    configured: bool,
    /// What the loudspeaker plays, kept for the echo canceller of a
    /// listening thread that did not start with the voice.
    reference: Option<ReferenceReader>,
    /// The microphone's level while no listening thread reads it.
    probe: Option<Probe>,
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
            state: Arc::new(Mutex::new(State {
                speech: None,
                switch: None,
                listening: None,
                commands: None,
                mode: VoiceMode::Listen,
                listen: ListenState::Idle,
                key: Key::default(),
                device: None,
                voices: BTreeMap::new(),
                echo_cancellation: true,
                wake_word: true,
                lang: Lang::Fr,
                recognition: RecognitionModel::Light,
                configured: false,
                reference: None,
                probe: None,
            })),
            opening: Arc::default(),
            reopening: Mutex::new(None),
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
                state.wake_word = settings.wake_word;
                state.lang = settings.language;
                state.device.clone_from(&settings.input_device);
                state.voices.clone_from(&settings.voices);
                state.echo_cancellation = settings.echo_cancellation;
                state.recognition = settings.recognition_model;
            }
        }
        let parts = Arc::clone(&self.parts);
        let state = Arc::clone(&self.state);
        let events = self.events.clone();
        let levels = self.levels.clone();
        let opening = self.opening.lock().await;
        let health = tokio::task::spawn_blocking(move || {
            open::open(parts.as_ref(), &state, &levels, events)
        })
        .await
        .unwrap_or_else(|error| VoiceHealth::Failed {
            reason: format!("the voice start panicked: {error}"),
        });
        drop(opening);
        self.measure();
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

    /// The listening models were installed after the start (a first
    /// launch, or a recognition model chosen in the settings): opens the
    /// listening thread that could not start without them, or gives the
    /// running one the recognizer of the model chosen, so Jarvis hears his
    /// name, and with the model chosen, without a restart. Returns at once; the
    /// opening runs on a blocking thread after the start, and sends
    /// `voice.health` when it changes. Call it inside the async runtime.
    pub fn listening_installed(&self) {
        let parts = Arc::clone(&self.parts);
        let state = Arc::clone(&self.state);
        let events = self.events.clone();
        let levels = self.levels.clone();
        let opening = Arc::clone(&self.opening);
        let task = tokio::spawn(async move {
            let _opening = opening.lock().await;
            let to_core = events.clone();
            let health = tokio::task::spawn_blocking(move || {
                let health = open::hear_again(parts.as_ref(), &state, &levels, events);
                measure(parts.as_ref(), &mut state.lock(), &levels);
                health
            })
            .await;
            match health {
                Ok(Some(health)) => events::send(&to_core, VoiceEvent::Health { health }),
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "the listening opening panicked"),
            }
        });
        // One opening at a time: each waits for the opening lock, and one
        // this handle replaces still runs to its end.
        *self.reopening.lock() = Some(task);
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

    /// Opens or closes the microphone's level probe, after a change of what
    /// it depends on.
    fn measure(&self) {
        measure(self.parts.as_ref(), &mut self.state.lock(), &self.levels);
    }
}

/// Reads the microphone's level without the listening thread, while the
/// levels are reported, the listening thread does not run and the
/// microphone is not muted: before the voice starts on a first launch, and
/// while the listening models download. The probe follows the microphone
/// chosen; the listening thread takes the microphone over once it opens.
fn measure(parts: &dyn VoiceParts, state: &mut State, levels: &Levels) {
    let wanted =
        levels.is_reported() && state.listening.is_none() && state.mode != VoiceMode::Muted;
    let Some(audio) = wanted.then(|| parts.microphones()).flatten() else {
        state.probe = None;
        return;
    };
    if state
        .probe
        .as_ref()
        .is_some_and(|probe| probe.reads(state.device.as_deref()))
    {
        return;
    }
    // The microphone left before another opens.
    state.probe = None;
    state.probe = Some(Probe::start(audio, state.device.clone(), levels));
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

impl VoiceServiceClient {
    fn speak_inner(
        &self,
        text: &str,
        turn_id: TurnId,
        lang: Lang,
        still_relevant: Option<CancellationToken>,
    ) -> Result<(), VoiceError> {
        if still_relevant
            .as_ref()
            .is_some_and(CancellationToken::is_cancelled)
        {
            return Ok(());
        }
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
        // The voice reads numbers and Roman numerals in words; the HUD
        // keeps the sentence as written.
        let text = spoken(text, lang);
        // Never waits: the speaker's queue takes the sentence at once.
        let queued = speaker
            .enqueue(text.clone(), turn_id.clone(), lang, still_relevant)
            .map_err(|error| VoiceError::Synthesis(error.to_string()))?;
        if !queued {
            return Ok(());
        }
        // Its echo may come back: the listening thread's filter knows the
        // words it hears. A sentence of a silenced turn is never heard, and
        // the user's words like it are no echo.
        self.to_listening(Command::Said {
            turn_id,
            text,
            lang,
        });
        Ok(())
    }
}

#[async_trait]
impl VoiceLink for VoiceServiceClient {
    /// Refuses a language without a voice at once (ADR-0035): the core
    /// then shows the rest of the turn, with one warning, instead of the
    /// synthesis thread failing on every sentence. The voice and the echo
    /// filter get the sentence with its numbers, dates, times, units and
    /// Roman numerals in words (`reading`).
    async fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), VoiceError> {
        self.speak_inner(&text, turn_id, lang, None)
    }

    async fn speak_while(
        &self,
        text: String,
        turn_id: TurnId,
        lang: Lang,
        still_relevant: CancellationToken,
    ) -> Result<(), VoiceError> {
        self.speak_inner(&text, turn_id, lang, Some(still_relevant))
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

    async fn stop_turn(&self, turn_id: TurnId) {
        if let Ok(speaker) = self.speaker() {
            speaker.stop_turn(turn_id.clone());
        }
        // What the next turn says is another speech, however long this one's
        // task takes to end.
        self.to_listening(Command::TurnEnded(turn_id));
    }

    async fn release_turn(&self, turn_id: TurnId) {
        if let Ok(speaker) = self.speaker()
            && let Err(error) = speaker.release_turn(turn_id.clone())
        {
            tracing::warn!(%error, "cannot release the stopped turn");
        }
        // A sentence the task handed over as the stop came may be told to the
        // listening thread after it: only now does no more of it come.
        self.to_listening(Command::TurnEnded(turn_id));
    }

    async fn set_mode(&self, mode: VoiceMode) -> Result<(), VoiceError> {
        {
            let mut state = self.state.lock();
            state.mode = mode;
            state.send(Command::Mode(mode));
        }
        self.measure();
        Ok(())
    }

    async fn set_listen_state(&self, listen: ListenState) {
        let mut state = self.state.lock();
        state.listen = listen;
        state.send(Command::Listen(listen));
    }

    async fn push_to_talk(&self, pressed: bool, press: u32) {
        let key = Key { pressed, press };
        self.state.lock().push_to_talk(key, &self.events);
    }

    /// Applies the voices, the microphone, the echo canceller and the
    /// recognition model of `settings`. A voice that loads is warmed up
    /// first, on a blocking thread. A recognition model already installed
    /// loads on the listening thread at once; one still downloading loads
    /// when the installer reports it ready
    /// ([`listening_installed`](Self::listening_installed)).
    ///
    /// During the start, the values are kept and applied once the parts
    /// are open.
    async fn configure(&self, settings: &CoreSettings) -> Result<(), VoiceError> {
        let (switch, recognition) = {
            let mut state = self.state.lock();
            if state.device != settings.input_device {
                state.device.clone_from(&settings.input_device);
                state.send(Command::Device(settings.input_device.clone()));
            }
            if state.echo_cancellation != settings.echo_cancellation {
                state.echo_cancellation = settings.echo_cancellation;
                state.send(Command::EchoCancellation(settings.echo_cancellation));
            }
            if state.wake_word != settings.wake_word {
                state.wake_word = settings.wake_word;
                state.send(Command::WakeWord(settings.wake_word));
            }
            if state.lang != settings.language {
                state.lang = settings.language;
                state.send(Command::Language(settings.language));
            }
            let recognition = state.recognition != settings.recognition_model;
            state.recognition = settings.recognition_model;
            state.voices.clone_from(&settings.voices);
            state.configured = true;
            (state.switch.clone(), recognition)
        };
        // A microphone chosen before the listening thread runs: its level.
        self.measure();
        if recognition {
            self.listening_installed();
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

    /// The listening thread's microphones, or, before it opens, those the
    /// parts reach without a listening model.
    async fn input_devices(&self) -> Vec<AudioDevice> {
        let listening = self.state.lock().listening.as_ref().map(Listening::audio);
        // Before the listening thread opens no microphone has shown a gate.
        let Some((audio, gated)) = listening.or_else(|| {
            self.parts
                .microphones()
                .map(|audio| (audio, GatedMicrophones::default()))
        }) else {
            return Vec::new();
        };
        // Listing asks the audio system: off the async threads.
        let listed = tokio::task::spawn_blocking(move || audio.input_devices()).await;
        match listed {
            Ok(Ok(mut devices)) => {
                for device in &mut devices {
                    device.processed |= gated.contains(&device.id);
                }
                devices
            }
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
        self.measure();
    }

    fn levels(&self) -> watch::Receiver<VoiceLevels> {
        self.levels.subscribe()
    }

    fn take_events(&self) -> Option<mpsc::UnboundedReceiver<VoiceEvent>> {
        self.receiver.lock().take()
    }
}

#[cfg(test)]
mod tests {
    use jarvis_models::ManifestVoiceModels;

    use super::*;
    use crate::clock::SystemClock;

    /// The listening thread is told the end of a stopped turn twice: at the
    /// stop, and once its task sends nothing more.
    #[tokio::test]
    async fn the_end_of_a_stopped_turn_is_told_again_once_its_task_ends() {
        // Nothing is opened: no model is read.
        let dir = std::path::Path::new("");
        let models = Arc::new(ManifestVoiceModels::bundled(dir));
        let voice = VoiceServiceClient::new(Arc::new(SystemVoice::new(dir, models)));
        let (commands, told) = control::commands(Arc::new(SystemClock::start()));
        voice.state.lock().commands = Some(commands);
        let turn = TurnId::new("t1");
        let said = Command::Said {
            turn_id: turn.clone(),
            text: "Bonjour.".to_owned(),
            lang: Lang::Fr,
        };

        voice.stop_turn(turn.clone()).await;
        // Handed over as the stop came, told just after it.
        voice.to_listening(said.clone());
        voice.release_turn(turn.clone()).await;

        let ended = Command::TurnEnded(turn);
        assert_eq!(
            told.try_iter().collect::<Vec<_>>(),
            [ended.clone(), said, ended]
        );
    }
}
