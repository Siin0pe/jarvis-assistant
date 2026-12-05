//! The sentence queue: one thread synthesizes, another plays, so the next
//! sentence is ready when the previous one ends (EF-04).
//!
//! ```text
//! speak / end_turn / stop ──► synthesis thread ──► playback thread ──► AudioOutput
//!                             (joins short          (tts.started at a turn's
//!                              sentences)            first sound, tts.ended)
//! ```
//!
//! Each message carries its turn, and the channels keep their order: a
//! turn's end reaches the playback thread after the last of its sentences.
//! The playback channel holds one sentence: synthesis stays one sentence
//! ahead, never the whole answer.
//!
//! Stopping (JAR-101): the sentences sent between two stops form a
//! generation, with its own child of the speaker's [`CancellationToken`].
//! [`Speaker::stop`] cancels the current generation at once, from the
//! caller's thread: the output checks it at least every 10 ms, and both
//! threads drop what belongs to a cancelled generation (a queued sentence,
//! the late audio of a synthesis under way). The playback thread sends
//! `tts.ended` as soon as it sees the generation of the turn speaking
//! cancelled, without waiting for a synthesis under way. `stop` also sends a
//! marker down the command channel, in order with the sentences, so the
//! synthesis thread knows which turns the stop silenced.

use std::collections::HashSet;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::thread::JoinHandle;
use std::time::Duration;

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use super::ports::{AudioOutput, Speech, TtsEngine};

mod sentences;

use sentences::{Sentence, ShortSentences};

/// Settings of the [`Speaker`].
///
/// No default on purpose: the value is chosen by the speech synthesis bench
/// (JAR-86), not here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeakerSettings {
    /// A sentence shorter than this, in characters, waits for the next one
    /// of its turn and is spoken with it, so speech does not sound choppy.
    /// The turn's last sentence is spoken however short.
    pub min_sentence_chars: usize,
}

/// Why the [`Speaker`] could not take a sentence.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SpeakerError {
    /// A thread of the queue could not start.
    #[error("cannot start the speech thread: {0}")]
    Spawn(#[source] std::io::Error),
    /// The queue's threads have ended: the engine, the output or the events
    /// callback panicked. Seen at the first command after the synthesis
    /// thread found out.
    #[error("the speech queue has stopped")]
    Stopped,
}

/// Plays a turn's answer sentence by sentence (spec §6.1, EF-04).
///
/// The first sentence plays as soon as it is synthesized, while the next one
/// is synthesized. Events go to `events`: `tts.started` just before the first
/// sample of each turn goes to the output, `tts.ended` once its last sample
/// was handed to the output and [`end_turn`](Self::end_turn) is called, when
/// another turn starts speaking, or when [`stop`](Self::stop) cut it. A
/// sentence held because it is short waits for `end_turn`: the voice link
/// calls it when the core has sent the turn's last sentence (JAR-16).
///
/// Dropping the speaker stops the sound, drops the sentences not yet
/// synthesized and waits for its threads (and for a synthesis in progress).
#[derive(Debug)]
pub struct Speaker {
    /// Locked by every command, so that a sentence and a stop reach the
    /// synthesis thread in the order of their calls, each sentence with the
    /// generation it was sent in.
    queue: Mutex<Queue>,
    /// The parent of every generation: dropping the speaker cancels it.
    root: CancellationToken,
    threads: Vec<JoinHandle<()>>,
}

#[derive(Debug)]
struct Queue {
    /// `None` only while dropping: closing it ends the threads.
    commands: Option<Sender<ToSynthesis>>,
    /// The sentences sent since the last stop.
    generation: CancellationToken,
}

impl Speaker {
    /// Starts the synthesis and playback threads.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Spawn`] when the system refuses a thread.
    pub fn start(
        engine: Box<dyn TtsEngine>,
        output: Box<dyn AudioOutput>,
        settings: &SpeakerSettings,
        events: impl FnMut(VoiceEvent) + Send + 'static,
    ) -> Result<Self, SpeakerError> {
        let root = CancellationToken::new();
        let (commands, from_core) = mpsc::channel();
        let (to_playback, from_synthesis) = mpsc::sync_channel(1);
        let playback = std::thread::Builder::new()
            .name("jarvis-tts-playback".to_owned())
            .spawn(move || play(output, &from_synthesis, events))
            .map_err(SpeakerError::Spawn)?;
        let short = ShortSentences::new(settings.min_sentence_chars);
        // When this spawn fails, `to_playback` is dropped with the closure:
        // the playback thread ends by itself.
        let synthesis = std::thread::Builder::new()
            .name("jarvis-tts-synthesis".to_owned())
            .spawn(move || synthesize(engine, &from_core, &to_playback, short))
            .map_err(SpeakerError::Spawn)?;
        Ok(Self {
            queue: Mutex::new(Queue {
                commands: Some(commands),
                generation: root.child_token(),
            }),
            root,
            threads: vec![synthesis, playback],
        })
    }

    /// Queues one sentence of `turn_id`'s answer (`tts.speak`), spoken with
    /// the voice of `lang`. A sentence of a new turn ends the previous one.
    /// A sentence of a turn that a [`stop`](Self::stop) silenced is dropped.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Stopped`] when the queue's threads have ended.
    pub fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), SpeakerError> {
        let queue = self.queue.lock();
        queue.send(ToSynthesis::Sentence {
            sentence: Sentence {
                text,
                turn_id,
                lang,
            },
            generation: queue.generation.clone(),
        })
    }

    /// No more sentences for `turn_id`: a sentence held because it is short
    /// is spoken, and `tts.ended` follows the turn's last sample.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Stopped`] when the queue's threads have ended.
    pub fn end_turn(&self, turn_id: TurnId) -> Result<(), SpeakerError> {
        self.queue.lock().send(ToSynthesis::EndTurn(turn_id))
    }

    /// Stops speech within 100 ms and empties the queue (`tts.stop`, §6.1,
    /// EF-05): the sentence playing is cut, the sentences queued or being
    /// synthesized are dropped, and so is a short sentence held for the next
    /// one. `tts.ended` follows for the turn that was speaking.
    ///
    /// Every turn the queue had seen stays silent: a sentence of one of
    /// them that comes after the stop (the core may have been sending it as
    /// it stopped) is dropped. A sentence of any other turn is spoken: that
    /// turn started after the stop. A turn whose very first sentence comes
    /// after the stop cannot be told from a new one, and is spoken.
    pub fn stop(&self) {
        let mut queue = self.queue.lock();
        queue.generation.cancel();
        queue.generation = self.root.child_token();
        if queue.send(ToSynthesis::Stop).is_err() {
            // The threads have ended: nothing plays any more.
            tracing::debug!("stop sent to a speech queue that has stopped");
        }
    }
}

impl Queue {
    fn send(&self, command: ToSynthesis) -> Result<(), SpeakerError> {
        self.commands
            .as_ref()
            .ok_or(SpeakerError::Stopped)?
            .send(command)
            .map_err(|_| SpeakerError::Stopped)
    }
}

impl Drop for Speaker {
    fn drop(&mut self) {
        self.root.cancel();
        // Closing the channel ends the synthesis thread, which closes the
        // playback thread's.
        self.queue.get_mut().commands = None;
        for thread in self.threads.drain(..) {
            if thread.join().is_err() {
                tracing::error!("a speech thread panicked");
            }
        }
    }
}

enum ToSynthesis {
    Sentence {
        sentence: Sentence,
        generation: CancellationToken,
    },
    EndTurn(TurnId),
    Stop,
}

enum ToPlayback {
    Speech {
        turn_id: TurnId,
        speech: Speech,
        generation: CancellationToken,
    },
    EndTurn(TurnId),
}

/// The turns under way as the queue knows them: those seen since the last
/// stop, and those a stop silenced. A turn leaves both at its end, since
/// `end_turn` comes after its last sentence: they hold only the turns that
/// may still send one.
#[derive(Debug, Default)]
struct Turns {
    seen: HashSet<TurnId>,
    silenced: HashSet<TurnId>,
}

impl Turns {
    /// Whether `turn_id` may still speak; notes it as seen if so.
    fn admit(&mut self, turn_id: &TurnId) -> bool {
        if self.silenced.contains(turn_id) {
            return false;
        }
        if !self.seen.contains(turn_id) {
            self.seen.insert(turn_id.clone());
        }
        true
    }

    /// The end of `turn_id`, which is forgotten: whether it may still speak
    /// (no stop silenced it).
    fn end(&mut self, turn_id: &TurnId) -> bool {
        self.seen.remove(turn_id);
        !self.silenced.remove(turn_id)
    }

    fn stop(&mut self) {
        self.silenced.extend(self.seen.drain());
    }
}

fn synthesize(
    mut engine: Box<dyn TtsEngine>,
    commands: &Receiver<ToSynthesis>,
    playback: &SyncSender<ToPlayback>,
    mut short: ShortSentences,
) {
    let mut turns = Turns::default();
    // The generation of the last sentence received: a held short sentence
    // belongs to it, since a stop drops what is held.
    let mut current = CancellationToken::new();
    let mut speak = |sentence: Sentence, generation: &CancellationToken| {
        // Stopped: what is still queued is never heard, so not synthesized.
        if generation.is_cancelled() {
            return true;
        }
        let speech = match engine.synthesize(&sentence.text, sentence.lang) {
            Ok(speech) => speech,
            // The turn goes on: its text is on the HUD, and the next
            // sentence may work.
            Err(error) => {
                tracing::warn!(turn_id = %sentence.turn_id, %error, "cannot synthesize a sentence");
                return true;
            }
        };
        playback
            .send(ToPlayback::Speech {
                turn_id: sentence.turn_id,
                speech,
                generation: generation.clone(),
            })
            .is_ok()
    };
    for command in commands {
        let open = match command {
            ToSynthesis::Sentence {
                sentence,
                generation,
            } => {
                if !turns.admit(&sentence.turn_id) {
                    continue;
                }
                current = generation;
                short
                    .push(sentence)
                    .into_iter()
                    .all(|ready| speak(ready, &current))
            }
            ToSynthesis::EndTurn(turn_id) => {
                // A stopped turn has ended already on the playback side.
                if !turns.end(&turn_id) {
                    continue;
                }
                short
                    .end_turn(&turn_id)
                    .is_none_or(|held| speak(held, &current))
                    && playback.send(ToPlayback::EndTurn(turn_id)).is_ok()
            }
            ToSynthesis::Stop => {
                turns.stop();
                short.clear();
                true
            }
        };
        if !open {
            // Nobody plays any more: the playback thread ended.
            return;
        }
    }
}

/// How often the playback thread, waiting for a turn's next sentence,
/// checks whether a stop cut that turn: as often as the output checks it
/// while playing (`AudioOutput::play`).
const STOP_CHECK: Duration = Duration::from_millis(10);

fn play(
    mut output: Box<dyn AudioOutput>,
    from_synthesis: &Receiver<ToPlayback>,
    mut events: impl FnMut(VoiceEvent),
) {
    // The turn whose `tts.started` was sent and not yet its `tts.ended`,
    // with the generation of its last sentence.
    let mut speaking: Option<(TurnId, CancellationToken)> = None;
    loop {
        let message = match &speaking {
            // At rest: nothing to check, so no wake-up (ENF-02).
            None => match from_synthesis.recv() {
                Ok(message) => message,
                Err(_) => break,
            },
            // A stop ends the turn now, not once the synthesis thread,
            // maybe busy with the next sentence, reads the stop.
            Some((_, generation)) if generation.is_cancelled() => {
                end(&mut speaking, &mut events);
                continue;
            }
            Some(_) => match from_synthesis.recv_timeout(STOP_CHECK) {
                Ok(message) => message,
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => break,
            },
        };
        match message {
            // Late audio of a stopped generation, or nothing to hear
            // (punctuation only): no `tts.started` for it.
            ToPlayback::Speech {
                speech, generation, ..
            } if generation.is_cancelled() || speech.samples.is_empty() => {}
            ToPlayback::Speech {
                turn_id,
                speech,
                generation,
            } => {
                if speaking.as_ref().map(|(speaking, _)| speaking) != Some(&turn_id) {
                    end(&mut speaking, &mut events);
                    events(VoiceEvent::TtsStarted {
                        turn_id: turn_id.clone(),
                    });
                }
                speaking = Some((turn_id.clone(), generation.clone()));
                if let Err(error) = output.play(&speech, &generation) {
                    tracing::warn!(turn_id = %turn_id, %error, "cannot play a sentence");
                }
            }
            ToPlayback::EndTurn(turn_id) => {
                if speaking.as_ref().map(|(speaking, _)| speaking) == Some(&turn_id) {
                    end(&mut speaking, &mut events);
                }
            }
        }
    }
    end(&mut speaking, &mut events);
}

/// Sends `tts.ended` for the turn speaking, if any.
fn end(speaking: &mut Option<(TurnId, CancellationToken)>, events: &mut impl FnMut(VoiceEvent)) {
    if let Some((turn_id, _)) = speaking.take() {
        events(VoiceEvent::TtsEnded { turn_id });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A turn is forgotten at its end, silenced or not: a session of many
    /// turns keeps no id.
    #[test]
    fn turns_are_forgotten_at_their_end() {
        let mut turns = Turns::default();
        let (a, b) = (TurnId::new("a"), TurnId::new("b"));
        assert!(turns.admit(&a));
        turns.stop();
        assert!(!turns.admit(&a), "silenced");
        assert!(turns.admit(&b));
        assert!(!turns.end(&a), "a stopped turn does not speak its end");
        assert!(turns.end(&b));
        assert!(
            turns.seen.is_empty() && turns.silenced.is_empty(),
            "{turns:?}"
        );
    }
}
