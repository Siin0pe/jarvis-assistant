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
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use jarvis_protocol::{Lang, VoiceEvent, VoiceHealth, VoiceMode};
use tokio::sync::mpsc::UnboundedSender;

use super::config::{ECHO_TAIL, READ_EVERY, capture_settings, detector_settings, vad_settings};
use super::control::{Command, Gate, Wanted};
use super::events;
use super::hearing::{Hearing, Read};
use super::ports::{ListeningParts, LoadRecognizer, VoiceStartError, WakeWord};
use crate::aec::{CancellerSettings, EchoCanceller, ReferenceReader};
use crate::capture::{AudioBackend, AudioCapture, CaptureError};
use crate::clock::Clock;
use crate::echo::{EchoFilter, EchoSettings};
use crate::levels::{InputMeter, Levels};
use crate::speech::{SpeechDetector, SpeechEvent};
use crate::stt::EndpointSettings;
use crate::vad::Vad;

/// The running listening thread. Dropping it ends the thread at its next
/// frame, and the microphone with it.
pub(super) struct Listening {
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
    /// The thread's command queue, filled by the client.
    pub(super) commands: Receiver<Command>,
    /// The time the thread waits between frames on; its command sender wakes
    /// the sleeper so a command is applied at once (JAR-129).
    pub(super) clock: Arc<dyn Clock>,
}

impl Listening {
    /// Starts the thread, which loads the recognizer, then opens the
    /// microphone, unless muted; returns once it did, so the voice is
    /// `ready` only when Jarvis hears. With or without a microphone or a
    /// recognizer: what is missing comes back as the health beside the
    /// thread (the microphone first), and a later command (a mode, a
    /// device) opens the microphone again.
    pub(super) fn start(
        parts: ListeningParts,
        start: Start,
        levels: &Levels,
        events: UnboundedSender<VoiceEvent>,
    ) -> Result<(Self, Option<VoiceHealth>), VoiceStartError> {
        let Start {
            wanted,
            speech_ready,
            reference,
            commands,
            clock,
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
                    unheard: None,
                    started: false,
                    events,
                    clock,
                };
                // Without a recognizer, requests are typed: the HUD says why.
                match recognizer.map(|load| hearing(load, lang)) {
                    Some(Ok(hearing)) => thread.hearing = Some(hearing),
                    Some(Err(reason)) => thread.unheard = Some(VoiceHealth::Failed { reason }),
                    None => {}
                }
                // What the core asked during the load (a mute, another
                // microphone, the sentences said) before the microphone
                // opens: a mute during the load never opens it.
                while let Ok(command) = commands.try_recv() {
                    thread.apply(command);
                }
                thread.started = true;
                let missing = if thread.gate.mode == VoiceMode::Muted {
                    None
                } else {
                    thread.try_open().err()
                };
                // The microphone first, then the recognizer.
                let health = missing
                    .map(|missing| missing.health())
                    .or_else(|| thread.unheard.clone());
                if opened.send(health).is_err() {
                    tracing::debug!("the voice start stopped waiting for the microphone");
                }
                thread.run(&commands);
            })
            .map_err(|error| VoiceStartError::Thread(error.to_string()))?;
        let health = open.recv().map_err(|_thread_ended| {
            VoiceStartError::Thread("the listening thread ended while it started".to_owned())
        })?;
        Ok((Self { audio: parts.audio }, health))
    }

    /// The microphones.
    pub(super) fn audio(&self) -> Arc<dyn AudioBackend> {
        Arc::clone(&self.audio)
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
    /// Why requests are not heard: the recognizer did not load.
    unheard: Option<VoiceHealth>,
    /// The start is over: a command may open the microphone.
    started: bool,
    events: UnboundedSender<VoiceEvent>,
    /// The time between frames, and the sleep a command cuts short
    /// (JAR-129).
    clock: Arc<dyn Clock>,
}

impl Thread {
    /// Opens the microphone.
    fn try_open(&mut self) -> Result<(), CaptureError> {
        let capture =
            AudioCapture::start(self.audio.as_ref(), &capture_settings(self.device.clone()))?;
        self.capture = Some(capture);
        Ok(())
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
            // thread waits for one, rather than wake every frame.
            let command = if self.capture.is_some() {
                match commands.try_recv() {
                    Ok(command) => Some(command),
                    Err(TryRecvError::Empty) => {
                        // The sender wakes this sleep, so a command is
                        // applied at once, not at the end of the frame.
                        self.clock.sleep(READ_EVERY);
                        match commands.try_recv() {
                            Ok(command) => Some(command),
                            Err(TryRecvError::Empty) => None,
                            Err(TryRecvError::Disconnected) => return,
                        }
                    }
                    Err(TryRecvError::Disconnected) => return,
                }
            } else {
                match commands.recv() {
                    Ok(command) => Some(command),
                    Err(_disconnected) => return,
                }
            };
            if let Some(command) = command {
                self.apply(command);
            }
            let Some(capture) = self.capture.as_mut() else {
                continue;
            };
            raw.clear();
            let read = capture.read(&mut raw);
            // The echo filter compares its own readings; the levels are
            // measured on the clock a test can step (JAR-129).
            let now = Instant::now();
            let clock_now = self.clock.now();
            self.meter.feed(&raw, clock_now);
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
            // The detector's own event, as the core receives it: a start is
            // `voice.speech_start`, and an end is not an event of its own
            // (JAR-13).
            if self.gate.open()
                && found
                    .iter()
                    .any(|event| event.voice_event() == Some(VoiceEvent::SpeechStart))
            {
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
            Ok(None) => {}
            Ok(Some(woke_at)) => {
                wake.reset();
                // At rest, the transcript tells a call first (JAR-95),
                // whether or not its speech has ended (JAR-229).
                match self.hearing.as_mut() {
                    Some(hearing) if !self.gate.open() => hearing.wake_heard(woke_at),
                    _ => events::send(&self.events, VoiceEvent::Wake),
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
        } else if self.capture.is_none() && self.started {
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
        match self.try_open() {
            Ok(()) => {
                self.restart_canceller();
                // Without a recognizer the voice is still not ready.
                self.report(self.unheard.clone().unwrap_or(VoiceHealth::Ready));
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
