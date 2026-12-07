//! The listening thread: microphone, echo cancellation, sound level, speech
//! detection, the wake word, and the recognizer fed from a speech start
//! (spec §6.1, JAR-111).
//!
//! ```text
//! commands ──► jarvis-listen thread: AudioCapture ──► InputMeter (levels)
//!                                                 └─► EchoCanceller ──► SpeechDetector ──► voice.speech_start
//!                                                                                      ├─► WakeWord ──► voice.wake
//!                                                                                      └─► Hearing ──► voice.final, voice.bargein
//! ```
//!
//! The thread reads the microphone once a frame (32 ms), waiting on its
//! command channel in between, so a command is applied at once. The core
//! owns the listening state; the thread only follows it: an utterance
//! counts while the conversation is active, or while the push-to-talk key
//! is held in that mode, never while muted. While Jarvis speaks, a voice
//! over him cuts him in every state (EF-05).
//!
//! The recognizer loads first thing on the thread (JAR-96), which raises
//! it above other programs as it does (ADR-0035).

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use jarvis_protocol::{Lang, VoiceEvent, VoiceHealth, VoiceMode};
use tokio::sync::mpsc::UnboundedSender;

use super::control::{self, Command, Gate, Wanted};
use super::events;
use super::hearing::{Hearing, Read};
use super::ports::{ListeningParts, LoadRecognizer, VoiceStartError, WakeWord};
use crate::aec::{CancellerSettings, EchoCanceller, ReferenceReader};
use crate::capture::{AudioBackend, AudioCapture, CaptureError, CaptureSettings};
use crate::echo::{EchoFilter, EchoSettings};
use crate::levels::{InputMeter, Levels};
use crate::silero::SileroVadSettings;
use crate::speech::{SpeechDetector, SpeechDetectorSettings, SpeechEvent};
use crate::stt::EndpointSettings;
use crate::vad::Vad;

/// How often the thread reads the microphone: one speech detection frame,
/// [`FRAME_SAMPLES`](crate::FRAME_SAMPLES) at [`SAMPLE_RATE`](crate::SAMPLE_RATE).
const READ_EVERY: Duration = Duration::from_millis(32);

/// Audio the capture ring holds while the thread is busy (a transcription,
/// JAR-96): past it, the newest audio is dropped and counted.
const CAPTURE_BUFFER: Duration = Duration::from_secs(1);

/// Audio kept before a detected start (ADR-0033).
const PRE_SPEECH: Duration = Duration::from_millis(1_200);

/// How long the echo canceller runs after the last sample Jarvis played:
/// 1.1 s, proposed in ADR-0036 (AEC3's delay reach and a living room's
/// reverberation, `AGENTS.md`'s numbers table).
const ECHO_TAIL: Duration = Duration::from_millis(1_100);

/// Silero VAD's settings (ADR-0033, the bench of JAR-84): the detector's,
/// and the delays the end of an utterance accounts for.
pub(super) fn vad_settings() -> SileroVadSettings {
    SileroVadSettings {
        threshold: 0.5,
        min_silence: Duration::from_millis(500),
        min_speech: Duration::from_millis(250),
        max_speech: Duration::from_secs(20),
        threads: 1,
    }
}

/// The detector's history holds the longest utterance read back: the
/// audio before it, the longest speech, the silence that ends it, and the
/// audio read since, at most the capture ring after a busy moment. So an
/// utterance is always read back whole.
fn detector_settings() -> SpeechDetectorSettings {
    let vad = vad_settings();
    SpeechDetectorSettings {
        history: PRE_SPEECH + vad.max_speech + vad.min_silence + CAPTURE_BUFFER,
        pre_speech: PRE_SPEECH,
    }
}

/// The running listening thread. Dropping it ends the thread at its next
/// frame, and the microphone with it.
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

/// What the listening thread is started with, beside its parts.
pub(super) struct Start {
    /// What the core asked so far.
    pub(super) wanted: Wanted,
    /// Whether the voice speaks: only then does the thread report the
    /// microphone in `voice.health`, which would otherwise hide why the
    /// voice failed.
    pub(super) speech_ready: bool,
    /// What the loudspeaker plays, for the echo canceller; `None` without
    /// a voice.
    pub(super) reference: Option<ReferenceReader>,
    /// The thread's command queue ([`commands`]).
    pub(super) commands: (Sender<Command>, Receiver<Command>),
}

impl Listening {
    /// Starts the thread, which loads the recognizer, then opens the
    /// microphone, unless muted; returns once it did, so the voice is
    /// `ready` only when Jarvis hears. With or without a microphone: a
    /// missing one comes back as the error beside the thread, and a later
    /// command (a mode, a device) opens it again.
    pub(super) fn start(
        parts: ListeningParts,
        start: Start,
        levels: &Levels,
        events: UnboundedSender<VoiceEvent>,
    ) -> Result<(Self, Option<CaptureError>), VoiceStartError> {
        let Start {
            wanted,
            speech_ready,
            reference,
            commands: (commands, received),
        } = start;
        let detector = SpeechDetector::new(parts.vad, &detector_settings())
            .map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        let gate = Gate {
            mode: wanted.mode,
            listen: wanted.listen,
            pressed: false,
        };
        let canceller = reference.map(|reference| {
            let mut canceller =
                EchoCanceller::new(reference, &CancellerSettings { tail: ECHO_TAIL });
            canceller.set_enabled(wanted.echo_cancellation);
            canceller
        });
        let audio = Arc::clone(&parts.audio);
        let device = wanted.device;
        let wake = parts.wake;
        let meter = levels.input_meter();
        let recognizer = parts.recognizer;
        let lang = wanted.lang;
        // The microphone opens once the recognizer has loaded (Nemotron:
        // 17.5 s on the reference machine), and the start waits for it:
        // opened before, nothing read it meanwhile and the first request
        // was lost while `voice.health` said `ready` (JAR-139).
        let (opened, open) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("jarvis-listen".to_owned())
            .spawn(move || {
                // The engine is made on this thread and never leaves it.
                let mut thread = Thread {
                    audio,
                    device,
                    capture: None,
                    canceller,
                    detector,
                    hearing: None,
                    wake,
                    meter,
                    gate,
                    speech_ready,
                    events,
                };
                match recognizer.map(|load| hearing(load, lang)) {
                    Some(Ok(hearing)) => thread.hearing = Some(hearing),
                    // Requests are typed meanwhile: the HUD says why.
                    Some(Err(reason)) => thread.report(VoiceHealth::Failed { reason }),
                    None => {}
                }
                let missing = thread.open_first();
                if opened.send(missing).is_err() {
                    tracing::debug!("the voice start stopped waiting for the microphone");
                }
                thread.run(&received);
            })
            .map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        let missing = open.recv().map_err(|_thread_ended| {
            VoiceStartError::Thread("the listening thread ended while it started".to_owned())
        })?;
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
        control::send(&self.commands, command);
    }
}

/// Loads the recognizer, or says why it cannot, for `voice.health`.
fn hearing(load: LoadRecognizer, lang: Lang) -> Result<Hearing, String> {
    let failed = |error: &dyn std::fmt::Display| {
        tracing::warn!(%error, "no speech recognition");
        format!("speech recognition: {error}")
    };
    let engine = load().map_err(|error| failed(&error))?;
    let filter = EchoFilter::new(EchoSettings::default()).map_err(|error| failed(&error))?;
    let settings = EndpointSettings::with_detector(&vad_settings());
    Hearing::new(engine, &settings, filter, lang).map_err(|error| failed(&error))
}

fn capture_settings(device: Option<String>) -> CaptureSettings {
    CaptureSettings {
        device,
        buffer: CAPTURE_BUFFER,
    }
}

struct Thread {
    audio: Arc<dyn AudioBackend>,
    device: Option<String>,
    /// `None` while muted or after the microphone was lost.
    capture: Option<AudioCapture>,
    /// `None` without a voice: nothing to remove.
    canceller: Option<EchoCanceller>,
    detector: SpeechDetector<Box<dyn Vad>>,
    /// `None` without a recognizer.
    hearing: Option<Hearing>,
    wake: Option<Box<dyn WakeWord>>,
    meter: InputMeter,
    gate: Gate,
    speech_ready: bool,
    events: UnboundedSender<VoiceEvent>,
}

impl Thread {
    /// Opens the microphone at start, unless muted: the error of a missing
    /// one goes back to the start, which reports it.
    fn open_first(&mut self) -> Option<CaptureError> {
        if self.gate.mode == VoiceMode::Muted {
            return None;
        }
        match AudioCapture::start(self.audio.as_ref(), &capture_settings(self.device.clone())) {
            Ok(capture) => {
                self.capture = Some(capture);
                None
            }
            Err(error) => Some(error),
        }
    }

    fn run(&mut self, commands: &Receiver<Command>) {
        // Jarvis may have spoken while the recognizer loaded.
        self.restart_canceller();
        let mut raw = Vec::new();
        let mut clean = Vec::new();
        let mut found = Vec::new();
        let mut heard = Vec::new();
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
            raw.clear();
            let read = capture.read(&mut raw);
            let now = Instant::now();
            self.meter.feed(&raw, now);
            let samples = match self.canceller.as_mut() {
                Some(canceller) => {
                    clean.clear();
                    canceller.process(&raw, &mut clean);
                    &clean
                }
                None => &raw,
            };
            found.clear();
            self.detector.push(samples, &mut found);
            if self.gate.open() && found.iter().any(|e| matches!(e, SpeechEvent::Start { .. })) {
                self.send(VoiceEvent::SpeechStart);
            }
            self.hear_wake(&found);
            if let Some(hearing) = self.hearing.as_mut() {
                let read = Read {
                    samples,
                    speech: &found,
                    at_ms: epoch_ms(),
                    now,
                    requests: self.gate.open(),
                };
                hearing.hear(&read, &self.detector, &mut heard);
                for event in heard.drain(..) {
                    events::send(&self.events, event);
                }
            }
            if let Err(error) = read {
                self.capture = None;
                self.end_audio();
                self.report(error.health());
            }
        }
    }

    fn hear_wake(&mut self, found: &[SpeechEvent]) {
        let Some(wake) = self.wake.as_mut() else {
            return;
        };
        if !self.gate.hears_wake() {
            return;
        }
        match wake.hear(found, self.detector.history()) {
            Ok(false) => {}
            Ok(true) => {
                wake.reset();
                // At rest, the transcript tells a call first (JAR-95).
                let judged = !self.gate.open()
                    && self
                        .hearing
                        .as_mut()
                        .is_some_and(|hearing| hearing.wake_heard(&self.detector));
                if !judged {
                    events::send(&self.events, VoiceEvent::Wake);
                }
            }
            Err(error) => {
                wake.reset();
                tracing::warn!(%error, "wake word failed");
            }
        }
    }

    fn apply(&mut self, command: Command) {
        let was_open = self.gate.open();
        let now = Instant::now();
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
            Command::EchoCancellation(enabled) => {
                if let Some(canceller) = self.canceller.as_mut() {
                    canceller.set_enabled(enabled);
                }
            }
            Command::Language(lang) => {
                if let Some(hearing) = self.hearing.as_mut() {
                    hearing.set_language(lang);
                }
            }
            Command::Said {
                turn_id,
                text,
                lang,
            } => {
                if let Some(hearing) = self.hearing.as_mut() {
                    hearing.said(&turn_id, &text, lang, now);
                }
                return;
            }
            Command::Sounds(turn_id) => {
                if let Some(hearing) = self.hearing.as_mut() {
                    hearing.sounds(turn_id, now);
                }
                return;
            }
            Command::Silent(turn_id) => {
                if let Some(hearing) = self.hearing.as_mut() {
                    hearing.silent(&turn_id, now);
                }
                return;
            }
            Command::TurnEnded(turn_id) => {
                if let Some(hearing) = self.hearing.as_mut() {
                    hearing.turn_ended(&turn_id, now);
                }
                return;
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
        if !self.gate.hears_wake()
            && let Some(wake) = self.wake.as_mut()
        {
            wake.reset();
        }
        if was_open && !self.gate.open() && self.gate.mode == VoiceMode::Ptt {
            // The key released ends the utterance where the audio stops; a
            // gate closed otherwise drops it at the next block.
            if self.detector.finish().is_some() {
                tracing::debug!("utterance cut by the key");
            }
            if let Some(hearing) = self.hearing.as_mut() {
                let mut heard = Vec::new();
                hearing.finish(&self.detector, epoch_ms(), now, &mut heard);
                for event in heard {
                    events::send(&self.events, event);
                }
            }
        }
    }

    /// Opens the microphone again: after a mute, a change of microphone, or
    /// once it was lost (at the next command).
    fn open(&mut self) {
        match AudioCapture::start(self.audio.as_ref(), &capture_settings(self.device.clone())) {
            Ok(capture) => {
                self.capture = Some(capture);
                self.restart_canceller();
                self.report(VoiceHealth::Ready);
            }
            Err(error) => self.report(error.health()),
        }
    }

    /// The reference played while the microphone was closed, or while the
    /// recognizer loaded, was never heard: dropped.
    fn restart_canceller(&mut self) {
        if let Some(canceller) = self.canceller.as_mut() {
            canceller.restart();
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
        self.restart_canceller();
        if let Some(hearing) = self.hearing.as_mut() {
            hearing.drop_utterance();
        }
        if let Some(wake) = self.wake.as_mut() {
            wake.reset();
        }
        if self.detector.reset().is_some() {
            tracing::debug!("utterance dropped: the microphone stopped");
        }
    }

    fn send(&self, event: VoiceEvent) {
        events::send(&self.events, event);
    }
}

/// Now, in milliseconds since the Unix epoch: when a block was read, which
/// `voice.final`'s end of speech counts back from.
fn epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thread_reads_once_a_frame() {
        assert_eq!(
            READ_EVERY.as_micros(),
            crate::vad::FRAME_SAMPLES as u128 * 1_000_000 / u128::from(crate::vad::SAMPLE_RATE)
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

    #[test]
    fn the_detector_settings_are_valid() {
        vad_settings().check().unwrap();
    }
}
