//! Opening the voice's parts: the speech chain and the listening thread at
//! the start, and the listening thread again once its models are installed
//! (a first launch: the voice starts while the installer downloads them).

use std::sync::Arc;

use jarvis_protocol::{VoiceEvent, VoiceHealth};
use parking_lot::Mutex;
use tokio::sync::mpsc;

use super::control::{self, Command, CommandSender, Key, Recognizer, Wanted};
use super::listening::{Listening, Start};
use super::ports::{VoiceParts, VoiceStartError};
use super::{State, events};
use crate::aec::{EchoReference, EchoTap};
use crate::clock::{Clock, SystemClock};
use crate::levels::Levels;
use crate::tts::Speaker;

/// Speech the echo canceller's reference holds before the listening thread
/// reads it: the longest sentence the speaker hands to the output at once,
/// proposed. The end of a longer one keeps its echo, and the text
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
    if state.key != wanted.key {
        commands.send(Command::PushToTalk(state.key));
    }
    if state.device != wanted.device {
        // A copy: the command owns the device, the state keeps it.
        commands.send(Command::Device(state.device.clone()));
    }
    if state.echo_cancellation != wanted.echo_cancellation {
        commands.send(Command::EchoCancellation(state.echo_cancellation));
    }
    if state.wake_word != wanted.wake_word {
        commands.send(Command::WakeWord(state.wake_word));
    }
    if state.lang != wanted.lang {
        commands.send(Command::Language(state.lang));
    }
}

impl State {
    /// The push-to-talk key moved: told to the listening thread, or kept
    /// for the one to come. Without a thread nothing was heard, so a
    /// release is answered here.
    pub(super) fn push_to_talk(&mut self, key: Key, events: &mpsc::UnboundedSender<VoiceEvent>) {
        self.key = key;
        if self.commands.is_some() {
            self.send(Command::PushToTalk(key));
        } else if !key.pressed {
            events::send(events, VoiceEvent::Released { press: key.press });
        }
    }

    /// What the core asked of the listening thread so far.
    fn wanted(&self) -> Wanted {
        Wanted {
            device: self.device.clone(),
            mode: self.mode,
            listen: self.listen,
            key: self.key,
            echo_cancellation: self.echo_cancellation,
            wake_word: self.wake_word,
            lang: self.lang,
        }
    }
}

/// Opens the parts and records them in `state`. Blocking.
pub(super) fn open(
    parts: &dyn VoiceParts,
    state: &Arc<Mutex<State>>,
    levels: &Levels,
    events: mpsc::UnboundedSender<VoiceEvent>,
) -> VoiceHealth {
    let (wanted, voices, recognition) = {
        let state = state.lock();
        // Copies, here and below: the parts own theirs, the state keeps changing.
        (state.wanted(), state.voices.clone(), state.recognition)
    };
    // One clock for the listening thread and its command wake.
    let clock: Arc<dyn Clock> = Arc::new(SystemClock::start());
    let commands = control::commands(Arc::clone(&clock));
    let speech = parts.speech(&voices).and_then(|speech| {
        let (reference, reader) = EchoReference::new(REFERENCE_BUFFER);
        let to_core = events.clone();
        // The listening thread of the moment: the one opened later, once
        // its models are installed, hears the voice too.
        let to_listening = Arc::clone(state);
        let speaker = Speaker::start(
            speech.engine,
            Box::new(EchoTap::new(speech.output, reference)),
            Arc::clone(&clock),
            move |event| {
                // The listening thread hears the voice start and stop: the
                // lone-answer rule and the barge-in follow it.
                match &event {
                    VoiceEvent::TtsStarted { turn_id } => {
                        to_listening.lock().send(Command::Sounds(turn_id.clone()));
                        events::send(&to_core, event);
                    }
                    // The core first: a short word judged after his voice
                    // must reach it after the end of that voice.
                    VoiceEvent::TtsEnded { turn_id } | VoiceEvent::TtsSilent { turn_id } => {
                        let silent = Command::Silent(turn_id.clone());
                        events::send(&to_core, event);
                        to_listening.lock().send(silent);
                    }
                    _ => events::send(&to_core, event),
                }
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
    // The voice speaks while the recognizer loads: a typed
    // request is answered aloud meanwhile.
    let speaker = {
        let mut state = state.lock();
        // The listening thread takes the microphone over from the level's
        // probe.
        state.probe = None;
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
        state.speaker().ok()
    };
    let listening = match parts.listening(recognition) {
        Ok(listening) => Listening::start(
            listening,
            Start {
                wanted,
                speaker,
                reference,
                commands: commands.1,
                clock,
            },
            levels,
            events,
        ),
        Err(error) => {
            // Kept for the listening thread its models' install opens.
            state.lock().reference = reference;
            Err(error)
        }
    };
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

/// The listening models are installed, or another recognition model was
/// chosen: opens the listening thread when it did not start, or gives the
/// running one the recognizer of the model chosen, which it loads when it
/// lacks one or holds another model's. Returns the health to send, `None`
/// when there is nothing to report: the start has not run yet (it loads
/// them itself), the thread was already whole, or it reports its
/// recognizer's health itself. Blocking.
pub(super) fn hear_again(
    parts: &dyn VoiceParts,
    state: &Mutex<State>,
    levels: &Levels,
    events: mpsc::UnboundedSender<VoiceEvent>,
) -> Option<VoiceHealth> {
    let (started, running, recognition) = {
        let state = state.lock();
        (
            state.speech.is_some(),
            state.listening.is_some(),
            state.recognition,
        )
    };
    if !started {
        return None;
    }
    let listening = match parts.listening(recognition) {
        Ok(listening) => listening,
        Err(error) => {
            tracing::warn!(%error, "listening still cannot start");
            return Some(error.health());
        }
    };
    if running {
        // A thread without a recognizer, or with another model's, loads
        // it; one that has this model's ignores it.
        if let Some(load) = listening.recognizer {
            state.lock().send(Command::Recognizer(Recognizer::new(
                load,
                listening.recognition,
            )));
        }
        return None;
    }
    let clock: Arc<dyn Clock> = Arc::new(SystemClock::start());
    let commands = control::commands(Arc::clone(&clock));
    // Read and queued under one lock: a command that comes later goes to
    // the new queue.
    let (wanted, reference, speaker) = {
        let mut state = state.lock();
        state.commands = Some(commands.0.clone());
        state.probe = None;
        (state.wanted(), state.reference.take(), state.speaker().ok())
    };
    let speech_ready = speaker.is_some();
    let started = Listening::start(
        listening,
        Start {
            wanted,
            speaker,
            reference,
            commands: commands.1,
            clock,
        },
        levels,
        events,
    );
    let mut state = state.lock();
    match started {
        Ok((listening, health)) => {
            state.listening = Some(listening);
            tracing::info!("listening started once its models were installed");
            // Without a voice its failure stays the voice's health.
            speech_ready.then(|| health.unwrap_or(VoiceHealth::Ready))
        }
        Err(error) => {
            state.commands = None;
            tracing::warn!(%error, "listening did not start");
            Some(error.health())
        }
    }
}
