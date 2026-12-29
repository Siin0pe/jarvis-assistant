//! What the core and the speaker tell the listening thread: its commands,
//! what was asked before it started, and the gate that says whether what
//! the microphone hears is a request.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use jarvis_protocol::{Lang, ListenState, RecognitionModel, TurnId, VoiceMode};

use super::ports::LoadRecognizer;
use crate::clock::Clock;

/// The push-to-talk key.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct Key {
    pub(super) pressed: bool,
    /// The number of its last press, as the core gave it.
    pub(super) press: u32,
}

/// A change for the listening thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Command {
    /// `VoiceLink::set_mode`.
    Mode(VoiceMode),
    /// `set_listen_state`.
    Listen(ListenState),
    /// `push_to_talk`.
    PushToTalk(Key),
    /// `CoreSettings::wake_word`: whether saying « Jarvis » wakes him.
    WakeWord(bool),
    /// Another microphone (`CoreSettings::input_device`).
    Device(Option<String>),
    /// `CoreSettings::echo_cancellation`.
    EchoCancellation(bool),
    /// `CoreSettings::language`: the recognizer transcribes in it.
    Language(Lang),
    /// A sentence given to the voice (`VoiceLink::speak`): its echo may come.
    Said {
        /// Its turn.
        turn_id: TurnId,
        /// What Jarvis says.
        text: String,
        /// In which language.
        lang: Lang,
    },
    /// `tts.started`: Jarvis's voice sounds.
    Sounds(TurnId),
    /// `tts.ended`: it stopped.
    Silent(TurnId),
    /// `VoiceLink::turn_started`.
    TurnStarted(TurnId),
    /// `VoiceLink::end_turn`.
    TurnEnded(TurnId),
    /// A recognizer to load: its model was installed after the start, or
    /// another recognition model was chosen (ADR-0100). A thread without a
    /// recognizer, or with another model's, loads it.
    Recognizer(Recognizer),
}

/// A recognizer's load, sent once to the listening thread, and the model
/// it loads.
#[derive(Clone)]
pub(super) struct Recognizer {
    load: Arc<parking_lot::Mutex<Option<LoadRecognizer>>>,
    /// The model the load gives.
    pub(super) model: RecognitionModel,
}

impl Recognizer {
    pub(super) fn new(load: LoadRecognizer, model: RecognitionModel) -> Self {
        Self {
            load: Arc::new(parking_lot::Mutex::new(Some(load))),
            model,
        }
    }

    /// The load, the first time only.
    pub(super) fn take(&self) -> Option<LoadRecognizer> {
        self.load.lock().take()
    }
}

impl std::fmt::Debug for Recognizer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recognizer")
            .field("model", &self.model)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Recognizer {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.load, &other.load)
    }
}

impl Eq for Recognizer {}

/// What the core asked of the microphone before the thread started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Wanted {
    /// The microphone, `None` for the system default.
    pub(super) device: Option<String>,
    /// `VoiceLink::set_mode`.
    pub(super) mode: VoiceMode,
    /// `set_listen_state`.
    pub(super) listen: ListenState,
    /// `push_to_talk`.
    pub(super) key: Key,
    /// `CoreSettings::echo_cancellation`.
    pub(super) echo_cancellation: bool,
    /// `CoreSettings::wake_word`.
    pub(super) wake_word: bool,
    /// `CoreSettings::language`: the language the recognizer transcribes
    /// in.
    pub(super) lang: Lang,
}

/// The thread's command queue, made before the thread: the speaker's
/// events feed it as well (`tts.started`, `tts.ended`).
///
/// Unbounded on purpose: commands come from the core at the pace of the
/// user (a key, a setting, a state of the conversation) and from the
/// speaker a few per sentence, the thread reads them every frame, and
/// dropping one would leave a muted microphone open or Jarvis's echo taken
/// for the user.
pub(super) fn commands(clock: Arc<dyn Clock>) -> (CommandSender, Receiver<Command>) {
    let (commands, receiver) = mpsc::channel();
    (CommandSender { commands, clock }, receiver)
}

/// The sending end of the listening thread's queue, and the clock whose
/// sleeper it wakes so the command is applied before the next frame.
#[derive(Clone)]
pub(super) struct CommandSender {
    commands: Sender<Command>,
    clock: Arc<dyn Clock>,
}

impl CommandSender {
    /// Sends `command` to the listening thread, as long as it runs.
    pub(super) fn send(&self, command: Command) {
        if self.commands.send(command).is_err() {
            tracing::debug!("command sent to a listening thread that has ended");
        }
        self.clock.wake();
    }
}

/// Whether what the microphone hears is a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Gate {
    pub(super) mode: VoiceMode,
    pub(super) listen: ListenState,
    pub(super) pressed: bool,
    /// `CoreSettings::wake_word`: the name is listened for.
    pub(super) wake_word: bool,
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

    /// Jarvis's name is listened for in the listening mode, whatever the
    /// conversation's state, unless the user turned it off
    /// (`CoreSettings::wake_word`): at rest it opens one, during one it opens
    /// the window again.
    pub(super) fn hears_wake(self) -> bool {
        self.mode == VoiceMode::Listen && self.wake_word
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::{Arc, Clock, Command, Gate, ListenState, VoiceMode, commands};
    use crate::clock::SteppedClock;

    /// A command ends the listening thread's sleep without moving the
    /// clock, so it is applied before the next frame.
    #[test]
    fn a_command_wakes_the_listening_sleep_without_moving_the_clock() {
        let clock = Arc::new(SteppedClock::new());
        let (commands, receiver) = commands(Arc::clone(&clock) as Arc<dyn Clock>);
        let (ready, registered) = mpsc::channel();
        let worker_clock = Arc::clone(&clock);
        let started = Instant::now();
        let worker = std::thread::spawn(move || {
            let _worker = worker_clock.worker();
            ready.send(()).expect("the test sends a command");
            worker_clock.sleep(Duration::from_secs(5));
        });
        registered.recv().expect("the worker registered");
        // Let it enter the sleep the command then cuts short.
        clock.advance(Duration::ZERO);
        commands.send(Command::Mode(VoiceMode::Muted));
        worker.join().expect("the worker ends");
        assert!(
            started.elapsed() < Duration::from_secs(3),
            "the sleep went on without the command: {:?}",
            started.elapsed()
        );
        assert_eq!(clock.now(), Duration::ZERO);
        assert_eq!(
            receiver.recv().expect("the command came"),
            Command::Mode(VoiceMode::Muted)
        );
    }

    fn gate(mode: VoiceMode, listen: ListenState, pressed: bool) -> Gate {
        Gate {
            mode,
            listen,
            pressed,
            wake_word: true,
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
    fn the_wake_word_is_heard_in_the_listening_mode_only() {
        use ListenState::{Active, Idle, Paused};
        use VoiceMode::{Listen, Muted, Ptt};
        for listen in [Idle, Active, Paused] {
            assert!(gate(Listen, listen, false).hears_wake());
            assert!(!gate(Ptt, listen, false).hears_wake());
            assert!(!gate(Muted, listen, false).hears_wake());
            let off = Gate {
                wake_word: false,
                ..gate(Listen, listen, false)
            };
            assert!(!off.hears_wake(), "wake_word off: the name wakes nothing");
        }
    }
}
