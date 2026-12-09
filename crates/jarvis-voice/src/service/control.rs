//! What the core and the speaker tell the listening thread: its commands,
//! what was asked before it started, and the gate that says whether what
//! the microphone hears is a request.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

use jarvis_protocol::{Lang, ListenState, TurnId, VoiceMode};

use crate::clock::Clock;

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
    /// `CoreSettings::echo_cancellation`.
    EchoCancellation(bool),
    /// `CoreSettings::language`, for a transcript that does not tell its own.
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
    /// `VoiceLink::end_turn`.
    TurnEnded(TurnId),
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
    /// `CoreSettings::echo_cancellation`.
    pub(super) echo_cancellation: bool,
    /// `CoreSettings::language`: a transcript's language when the
    /// recognizer cannot tell.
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
/// sleeper it wakes so the command is applied before the next frame
/// (JAR-129).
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

    /// The wake word is listened for in the listening mode, whatever the
    /// conversation's state: at rest it opens one, during one it opens the
    /// window again (JAR-107).
    pub(super) fn hears_wake(self) -> bool {
        self.mode == VoiceMode::Listen
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::clock::SteppedClock;

    /// A command ends the listening thread's sleep without moving the
    /// clock, so it is applied before the next frame (JAR-129).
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
        }
    }
}
