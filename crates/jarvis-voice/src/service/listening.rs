//! The listening thread: microphone, sound level, speech detection, and an
//! utterance handed to the recognizer once it ends (spec §6.1).
//!
//! ```text
//! commands ──► jarvis-listen thread: AudioCapture ──► InputMeter (levels)
//!                                                 └─► SpeechDetector ──► voice.speech_start
//!                                                                    └─► Transcriber ──► voice.final
//! ```
//!
//! The thread reads the microphone once a frame (32 ms), waiting on its
//! command channel in between, so a command is applied at once. The core
//! owns the listening state; the thread only follows it: an utterance
//! counts while the conversation is active, or while the push-to-talk key
//! is held in that mode, never while muted.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use jarvis_protocol::{ListenState, VoiceEvent, VoiceHealth, VoiceMode};
use tokio::sync::mpsc::UnboundedSender;

use super::events;
use super::ports::{ListeningParts, Transcriber, VoiceStartError};
use crate::capture::{AudioBackend, AudioCapture, CaptureError, CaptureSettings};
use crate::levels::{InputMeter, Levels};
use crate::speech::{SpeechDetector, SpeechDetectorSettings, SpeechEvent};
use crate::vad::{SAMPLE_RATE, Vad};

/// How often the thread reads the microphone: one speech detection frame,
/// [`FRAME_SAMPLES`] at [`SAMPLE_RATE`].
const READ_EVERY: Duration = Duration::from_millis(32);

/// Audio the capture ring holds while the thread is busy (a transcription,
/// JAR-96): past it, the newest audio is dropped and counted.
const CAPTURE_BUFFER: Duration = Duration::from_secs(1);

/// Silence that ends speech (ADR-0033): the speech ended this long before
/// the detector said so.
pub(super) const MIN_SILENCE: Duration = Duration::from_millis(500);

/// Audio kept before a detected start (ADR-0033).
const PRE_SPEECH: Duration = Duration::from_millis(1_200);

/// Longest speech (ADR-0033).
pub(super) const MAX_SPEECH: Duration = Duration::from_secs(20);

/// The detector's history holds the longest utterance read back: the
/// audio before it, the longest speech, the silence that ends it, and the
/// audio read since, at most the capture ring after a busy moment. So an
/// utterance is always read back whole.
fn detector_settings() -> SpeechDetectorSettings {
    SpeechDetectorSettings {
        history: PRE_SPEECH + MAX_SPEECH + MIN_SILENCE + CAPTURE_BUFFER,
        pre_speech: PRE_SPEECH,
    }
}

/// How an utterance ended, for the time its speech ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// The detector heard [`MIN_SILENCE`] of silence after it.
    Silence,
    /// Cut where the audio stopped: the push-to-talk key was released.
    Cut,
}

/// A change for the listening thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Command {
    /// `voice.set_mode`.
    Mode(VoiceMode),
    /// `set_listen_state`.
    Listen(ListenState),
    /// `push_to_talk`.
    PushToTalk(bool),
    /// Another microphone (`CoreSettings::input_device`).
    Device(Option<String>),
}

/// What the core asked of the microphone before the thread started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Wanted {
    /// The microphone, `None` for the system default.
    pub(super) device: Option<String>,
    /// `voice.set_mode`.
    pub(super) mode: VoiceMode,
    /// `set_listen_state`.
    pub(super) listen: ListenState,
}

/// The running listening thread. Dropping it ends the thread at its next
/// frame, and the microphone with it.
///
/// Its command queue is unbounded on purpose: commands come from the core
/// at the pace of the user (a key, a setting, a state of the
/// conversation), the thread reads them every frame, and dropping one
/// would leave a muted microphone open.
pub(super) struct Listening {
    commands: Sender<Command>,
    /// The microphones, for `input_devices`.
    audio: Arc<dyn AudioBackend>,
}

impl std::fmt::Debug for Listening {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listening").finish_non_exhaustive()
    }
}

impl Listening {
    /// Opens the microphone, unless muted, then starts the thread, with
    /// or without a microphone: a missing one comes back as the error
    /// beside the thread, and a later command (a mode, a device) opens it
    /// again. `speech_ready` says whether the voice speaks: only then does
    /// the thread report the microphone in `voice.health`, which would
    /// otherwise hide why the voice failed.
    pub(super) fn start(
        parts: ListeningParts,
        wanted: Wanted,
        speech_ready: bool,
        levels: &Levels,
        events: UnboundedSender<VoiceEvent>,
    ) -> Result<(Self, Option<CaptureError>), VoiceStartError> {
        let detector = SpeechDetector::new(parts.vad, &detector_settings())
            .map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        let gate = Gate {
            mode: wanted.mode,
            listen: wanted.listen,
            pressed: false,
        };
        let (capture, missing) = if gate.mode == VoiceMode::Muted {
            (None, None)
        } else {
            match AudioCapture::start(
                parts.audio.as_ref(),
                &capture_settings(wanted.device.clone()),
            ) {
                Ok(capture) => (Some(capture), None),
                Err(error) => (None, Some(error)),
            }
        };
        let (commands, received) = mpsc::channel();
        let mut thread = Thread {
            audio: Arc::clone(&parts.audio),
            device: wanted.device,
            capture,
            detector,
            transcriber: parts.transcriber,
            meter: levels.input_meter(),
            gate,
            utterance: None,
            speech_ready,
            events,
        };
        std::thread::Builder::new()
            .name("jarvis-listen".to_owned())
            .spawn(move || thread.run(&received))
            .map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        Ok((
            Self {
                commands,
                audio: parts.audio,
            },
            missing,
        ))
    }

    /// The microphones.
    pub(super) fn audio(&self) -> Arc<dyn AudioBackend> {
        Arc::clone(&self.audio)
    }

    /// Sends `command` to the thread.
    pub(super) fn send(&self, command: Command) {
        if self.commands.send(command).is_err() {
            tracing::debug!("command sent to a listening thread that has ended");
        }
    }
}

fn capture_settings(device: Option<String>) -> CaptureSettings {
    CaptureSettings {
        device,
        buffer: CAPTURE_BUFFER,
    }
}

/// Whether what the microphone hears is a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Gate {
    mode: VoiceMode,
    listen: ListenState,
    pressed: bool,
}

impl Gate {
    /// An utterance counts while the conversation is active (`Listen`), or
    /// while the key is held (`Ptt`); never when muted.
    pub(super) fn open(self) -> bool {
        match self.mode {
            VoiceMode::Muted => false,
            VoiceMode::Listen => self.listen == ListenState::Active,
            VoiceMode::Ptt => self.pressed,
        }
    }
}

struct Thread {
    audio: Arc<dyn AudioBackend>,
    device: Option<String>,
    /// `None` while muted or after the microphone was lost.
    capture: Option<AudioCapture>,
    detector: SpeechDetector<Box<dyn Vad>>,
    transcriber: Option<Box<dyn Transcriber>>,
    meter: InputMeter,
    gate: Gate,
    /// Start of the utterance under way, while it counts.
    utterance: Option<u64>,
    speech_ready: bool,
    events: UnboundedSender<VoiceEvent>,
}

impl Thread {
    fn run(&mut self, commands: &Receiver<Command>) {
        let mut samples = Vec::new();
        let mut found = Vec::new();
        loop {
            // Without a microphone only a command can change anything: the
            // thread sleeps until one comes, rather than wake every frame.
            let command = if self.capture.is_some() {
                commands.recv_timeout(READ_EVERY)
            } else {
                commands
                    .recv()
                    .map_err(|_disconnected| RecvTimeoutError::Disconnected)
            };
            match command {
                Ok(command) => self.apply(command),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            let Some(capture) = self.capture.as_mut() else {
                continue;
            };
            samples.clear();
            let read = capture.read(&mut samples);
            self.meter.feed(&samples, Instant::now());
            found.clear();
            self.detector.push(&samples, &mut found);
            for event in found.drain(..) {
                self.on_speech(event, Ending::Silence);
            }
            if let Err(error) = read {
                self.capture = None;
                self.end_audio();
                self.report(error.health());
            }
        }
    }

    fn apply(&mut self, command: Command) {
        let was_open = self.gate.open();
        match command {
            Command::Mode(mode) => self.gate.mode = mode,
            Command::Listen(listen) => self.gate.listen = listen,
            Command::PushToTalk(pressed) => self.gate.pressed = pressed,
            Command::Device(device) => {
                if device != self.device {
                    self.device = device;
                    self.capture = None;
                    self.end_audio();
                }
            }
        }
        if self.gate.mode == VoiceMode::Muted {
            // The microphone is closed, not only ignored.
            if self.capture.take().is_some() {
                self.end_audio();
            }
        } else if self.capture.is_none() {
            self.open();
        }
        if was_open && !self.gate.open() {
            // The key released ends the utterance; a closed gate drops it.
            if self.gate.mode == VoiceMode::Ptt {
                if let Some(event) = self.detector.finish() {
                    self.on_speech(event, Ending::Cut);
                }
            } else {
                self.utterance = None;
            }
        }
    }

    /// Opens the microphone again: after a mute, a change of microphone, or
    /// once it was lost (at the next command).
    fn open(&mut self) {
        match AudioCapture::start(self.audio.as_ref(), &capture_settings(self.device.clone())) {
            Ok(capture) => {
                self.capture = Some(capture);
                self.report(VoiceHealth::Ready);
            }
            Err(error) => self.report(error.health()),
        }
    }

    /// Reports the microphone's state, only while the voice speaks: when
    /// speech failed, `voice.health` keeps saying why.
    fn report(&self, health: VoiceHealth) {
        if self.speech_ready {
            self.send(VoiceEvent::Health { health });
        }
    }

    /// The audio stopped (muted, another microphone, one lost): the
    /// utterance under way is dropped with the audio.
    fn end_audio(&mut self) {
        self.utterance = None;
        // Its end is the dropped utterance's.
        if self.detector.reset().is_some() {
            tracing::debug!("utterance dropped: the microphone stopped");
        }
    }

    fn on_speech(&mut self, event: SpeechEvent, ending: Ending) {
        match event {
            SpeechEvent::Start { from, .. } => {
                if self.gate.open() {
                    self.utterance = Some(from);
                    self.send(VoiceEvent::SpeechStart);
                }
            }
            SpeechEvent::End { at } => {
                if let Some(from) = self.utterance.take() {
                    self.transcribe(from, at, ending);
                }
            }
        }
    }

    /// Hands the utterance `from..at` to the recognizer, and sends what it
    /// heard as `voice.final`.
    fn transcribe(&mut self, from: u64, at: u64, ending: Ending) {
        let Some(transcriber) = self.transcriber.as_mut() else {
            tracing::debug!("utterance heard, no speech recognizer yet (JAR-96)");
            return;
        };
        let mut utterance = Vec::new();
        if let Err(error) = self.detector.history().read(from..at, &mut utterance) {
            tracing::warn!(%error, "utterance no longer in the history");
            return;
        }
        let speech_end_ms = speech_end_ms(self.detector.history().received() - at, ending);
        match transcriber.transcribe(&utterance) {
            Ok(Some(heard)) => self.send(VoiceEvent::Final {
                text: heard.text,
                lang: heard.lang,
                speech_end_ms,
            }),
            Ok(None) => tracing::debug!("utterance not understood"),
            Err(error) => tracing::warn!(%error, "speech recognition failed"),
        }
    }

    fn send(&self, event: VoiceEvent) {
        events::send(&self.events, event);
    }
}

/// When the speech ended, in milliseconds since the Unix epoch: `since`
/// samples were read after the end the detector gave, which comes
/// [`MIN_SILENCE`] after the speech when silence ended it, and is the
/// speech's own end when it was cut.
fn speech_end_ms(since: u64, ending: Ending) -> u64 {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        });
    let silence = match ending {
        Ending::Silence => u64::try_from(MIN_SILENCE.as_millis()).unwrap_or(0),
        Ending::Cut => 0,
    };
    now.saturating_sub(since * 1_000 / u64::from(SAMPLE_RATE) + silence)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gate(mode: VoiceMode, listen: ListenState, pressed: bool) -> Gate {
        Gate {
            mode,
            listen,
            pressed,
        }
    }

    #[test]
    fn a_request_counts_only_in_an_active_conversation_or_with_the_key_held() {
        use ListenState::{Active, Idle, Paused};
        use VoiceMode::{Listen, Muted, Ptt};
        assert!(gate(Listen, Active, false).open());
        assert!(!gate(Listen, Idle, false).open());
        assert!(!gate(Listen, Paused, true).open());
        assert!(gate(Ptt, Idle, true).open());
        assert!(!gate(Ptt, Active, false).open());
        assert!(!gate(Muted, Active, true).open());
    }

    #[test]
    fn the_thread_reads_once_a_frame() {
        assert_eq!(
            READ_EVERY.as_micros(),
            crate::vad::FRAME_SAMPLES as u128 * 1_000_000 / u128::from(SAMPLE_RATE)
        );
    }

    #[test]
    fn the_history_holds_the_longest_utterance_and_what_was_read_after_it() {
        let settings = detector_settings();
        assert_eq!(
            settings.history,
            Duration::from_millis(1_200 + 20_000 + 500 + 1_000)
        );
    }

    fn now_ms() -> u128 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis()
    }

    #[test]
    fn the_end_of_speech_is_before_the_silence_and_the_audio_read_since() {
        let before = now_ms();
        // 16 000 samples read since: 1 s, plus the 500 ms of silence.
        let end = u128::from(speech_end_ms(16_000, Ending::Silence));
        let after = now_ms();
        assert!(end >= before - 1_500 && end <= after - 1_500, "{end}");
    }

    #[test]
    fn a_cut_utterance_ends_where_the_audio_stopped() {
        let before = now_ms();
        let end = u128::from(speech_end_ms(16_000, Ending::Cut));
        let after = now_ms();
        assert!(end >= before - 1_000 && end <= after - 1_000, "{end}");
    }
}
