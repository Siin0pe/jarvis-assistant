//! The sentence queue: one thread synthesizes, another plays, so the next
//! sentence is ready when the previous one ends (EF-04).
//!
//! ```text
//! speak / end_turn / stop ──► synthesis thread ──► playback thread ──► AudioOutput
//!                             (joins short          (tts.started at a turn's
//!                              sentences)            first sound, tts.sentence
//!                                                    at each sentence's,
//!                                                    tts.ended)
//! ```
//!
//! Each message carries its turn, and the channels keep their order: a
//! turn's end reaches the playback thread after the last of its sentences.
//! The playback channel holds one sentence: synthesis stays one sentence
//! ahead, never the whole answer.
//!
//! Stopping: each turn gets its own child of the speaker's
//! [`CancellationToken`], carried by its sentences and their audio.
//! [`Speaker::stop`] cancels the tokens of every turn the queue knows, at
//! once, from the caller's thread: the output checks the token at least
//! every 10 ms, both threads drop what carries a cancelled one (a queued or
//! held sentence, the late audio of a synthesis under way), and `stop` wakes
//! the playback thread so that `tts.ended` does not wait for a synthesis.
//! A stopped turn keeps its cancelled token until its end: its later
//! sentences are dropped too.
//!
//! Both threads run above other programs (ADR-0032, ADR-0035), as far as
//! the system lets Jarvis without administrator rights.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
use std::thread::JoinHandle;

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use super::ports::{AudioOutput, Speech, TtsEngine};
use crate::clock::Clock;
use crate::priority::{SystemPriority, raise_voice_thread};

mod sentences;

use sentences::{Sentence, ShortSentences};

/// Settings of the [`Speaker`].
///
/// The default is the value the speech synthesis bench chose
/// (ADR-0032): a short sentence is spoken at once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpeakerSettings {
    /// A sentence shorter than this, in characters, waits for the next one
    /// of its turn and is spoken with it, so speech does not sound choppy.
    /// The turn's last sentence is spoken however short. 0 by default:
    /// joining short sentences costs 500 to 700 ms of first sound (ADR-0032).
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
/// sample of each turn goes to the output, `tts.sentence` just before the
/// first sample of each of its sentences, `tts.ended` once its last sample
/// was handed to the output and [`end_turn`](Self::end_turn) is called, when
/// another turn starts speaking, or when [`stop`](Self::stop) cut it. A
/// sentence held because it is short waits for `end_turn`: the voice link
/// calls it when the core has sent the turn's last sentence.
///
/// Dropping the speaker stops the sound within 10 ms of audio and drops the
/// sentences not yet synthesized, without waiting: its threads end by
/// themselves, the synthesis thread once the sentence it synthesizes is
/// done. [`shutdown`](Self::shutdown) also waits for them.
#[derive(Debug)]
pub struct Speaker {
    /// Locked by every command, so that a sentence and a stop reach the
    /// threads in the order of their calls.
    queue: Mutex<Queue>,
    /// The parent of every turn's token: dropping the speaker cancels it.
    root: CancellationToken,
    threads: Vec<JoinHandle<()>>,
}

#[derive(Debug)]
struct Queue {
    /// `None` only while dropping: closing it ends the synthesis thread.
    /// Unbounded: the core hands a turn's sentences here as the model
    /// streams them, and a full queue must never make its async thread wait
    /// on a synthesis that lasts as long as a sentence. It never blocks and
    /// never drops. ADR-0029's exception covers the voice events, not this
    /// queue.
    commands: Option<Sender<ToSynthesis>>,
    /// Wakes the playback thread at a stop. `None` only while dropping:
    /// the playback thread ends once every sender is gone.
    wake: Option<SyncSender<ToPlayback>>,
    /// Each turn under way. A turn leaves at its end: `end_turn` comes
    /// after its last sentence.
    turns: HashMap<TurnId, Turn>,
    /// The parent of the tokens of the turns started since the last stop,
    /// which cancels it and starts another: a turn that already left
    /// `turns` may still be playing its last sentences, and a stop cuts it
    /// too (the core ends its turn, then the user speaks over it).
    generation: CancellationToken,
}

/// A turn the queue takes sentences of.
#[derive(Debug)]
struct Turn {
    /// Its token, carried by its sentences.
    stop: CancellationToken,
    /// The sentences taken so far: the next one's index (`tts.sentence`).
    sentences: u32,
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
        clock: Arc<dyn Clock>,
        events: impl FnMut(VoiceEvent) + Send + 'static,
    ) -> Result<Self, SpeakerError> {
        let (commands, from_core) = mpsc::channel();
        let (to_playback, from_synthesis) = mpsc::sync_channel(1);
        let wake = to_playback.clone();
        let playback_clock = Arc::clone(&clock);
        let playback = std::thread::Builder::new()
            .name("jarvis-tts-playback".to_owned())
            .spawn(move || {
                // Registered before it may sleep on the clock.
                let _worker = playback_clock.register_worker();
                raise_voice_thread(&SystemPriority);
                play(output, &from_synthesis, events);
            })
            .map_err(SpeakerError::Spawn)?;
        let short = ShortSentences::new(settings.min_sentence_chars);
        // When this spawn fails, `to_playback` is dropped with the closure
        // and `wake` on return: the playback thread ends by itself.
        let synthesis = std::thread::Builder::new()
            .name("jarvis-tts-synthesis".to_owned())
            .spawn(move || {
                let _worker = clock.register_worker();
                raise_voice_thread(&SystemPriority);
                synthesize(engine, &from_core, &to_playback, short);
            })
            .map_err(SpeakerError::Spawn)?;
        let root = CancellationToken::new();
        Ok(Self {
            queue: Mutex::new(Queue {
                commands: Some(commands),
                wake: Some(wake),
                turns: HashMap::new(),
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
        let mut queue = self.queue.lock();
        let generation = queue.generation.clone();
        let turn = queue.turns.entry(turn_id.clone()).or_insert_with(|| Turn {
            stop: generation.child_token(),
            sentences: 0,
        });
        let stop = turn.stop.clone();
        let index = turn.sentences;
        turn.sentences = turn.sentences.saturating_add(1);
        queue.send(ToSynthesis::Sentence(Sentence {
            text,
            turn_id,
            lang,
            stop,
            index,
        }))
    }

    /// No more sentences for `turn_id`: a sentence held because it is short
    /// is spoken, and `tts.ended` follows the turn's last sample.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Stopped`] when the queue's threads have ended.
    pub fn end_turn(&self, turn_id: TurnId) -> Result<(), SpeakerError> {
        let mut queue = self.queue.lock();
        queue.turns.remove(&turn_id);
        queue.send(ToSynthesis::EndTurn(turn_id))
    }

    /// Stops speech within 100 ms and empties the queue (`tts.stop`, §6.1,
    /// EF-05): the sentence playing is cut, the sentences queued or being
    /// synthesized are dropped, and so is a short sentence held for the next
    /// one. `tts.ended` follows at once for the turn that was speaking.
    ///
    /// Every turn under way stays silent until its end: a sentence of one of
    /// them that comes after the stop (the core may have been sending it as
    /// it stopped) is dropped. A sentence of any other turn is spoken: that
    /// turn started after the stop. A turn whose very first sentence comes
    /// after the stop cannot be told from a new one, and is spoken.
    pub fn stop(&self) {
        let mut queue = self.queue.lock();
        // Every turn started so far, ended ones still playing included.
        queue.generation.cancel();
        queue.generation = self.root.child_token();
        // A full channel wakes the playback thread as well: its next
        // message is already there.
        if let Some(Err(TrySendError::Disconnected(_))) = queue
            .wake
            .as_ref()
            .map(|wake| wake.try_send(ToPlayback::Wake))
        {
            tracing::debug!("stop sent to a speech queue that has stopped");
        }
    }

    /// Stops as a drop does, then waits for both threads, a synthesis in
    /// progress included: nothing is played and no event is sent once it
    /// returns.
    ///
    /// Blocking: an async caller runs it on a blocking thread
    /// (`spawn_blocking`). A thread that panicked is logged.
    pub fn shutdown(mut self) {
        self.close();
        for thread in std::mem::take(&mut self.threads) {
            if thread.join().is_err() {
                tracing::error!("a speech thread panicked");
            }
        }
    }

    /// Cancels every turn and closes the channels: the playback thread
    /// stops its sentence, and both threads end without being waited for.
    fn close(&mut self) {
        self.root.cancel();
        // Closing the command channel ends the synthesis thread, which
        // closes the playback channel with `wake`.
        let queue = self.queue.get_mut();
        queue.commands = None;
        queue.wake = None;
    }
}

impl Queue {
    fn send(&self, command: ToSynthesis) -> Result<(), SpeakerError> {
        self.commands
            .as_ref()
            .ok_or(SpeakerError::Stopped)?
            .send(command)
            .map_err(|_closed| SpeakerError::Stopped)
    }
}

/// Never waits: a speaker dropped by an async task would hold its thread
/// until the synthesis under way ends. A panic in a thread left
/// behind reaches the panic hook of the logs.
impl Drop for Speaker {
    fn drop(&mut self) {
        self.close();
    }
}

enum ToSynthesis {
    Sentence(Sentence),
    EndTurn(TurnId),
}

enum ToPlayback {
    Speech {
        turn_id: TurnId,
        /// The sentence's index in its turn.
        sentence: u32,
        speech: Speech,
        stop: CancellationToken,
    },
    /// The sentence whose parts came before is whole, or was cut: the
    /// output plays what it still holds of it, or drops it once stopped.
    SentenceEnd(CancellationToken),
    EndTurn(TurnId),
    /// A stop: the turn speaking may have been cut.
    Wake,
}

fn synthesize(
    mut engine: Box<dyn TtsEngine>,
    commands: &Receiver<ToSynthesis>,
    playback: &SyncSender<ToPlayback>,
    mut short: ShortSentences,
) {
    let mut speak = |sentence: Sentence| {
        // Stopped: what is still queued is never heard, so not synthesized.
        if sentence.stop.is_cancelled() {
            return true;
        }
        // Each part plays as soon as it is computed; a voice that
        // cannot stream gives the whole sentence as one part.
        let mut open = true;
        let mut send = |speech: Speech| {
            open = playback
                .send(ToPlayback::Speech {
                    turn_id: sentence.turn_id.clone(),
                    sentence: sentence.index,
                    speech,
                    stop: sentence.stop.clone(),
                })
                .is_ok();
            open
        };
        if let Err(error) =
            engine.synthesize_parts(&sentence.text, sentence.lang, &sentence.stop, &mut send)
        {
            // The turn goes on: its text is on the HUD, and the next
            // sentence may work.
            tracing::warn!(turn_id = %sentence.turn_id, %error, "cannot synthesize a sentence");
        }
        open && playback
            .send(ToPlayback::SentenceEnd(sentence.stop))
            .is_ok()
    };
    for command in commands {
        let open = match command {
            ToSynthesis::Sentence(sentence) => short.push(sentence).into_iter().all(&mut speak),
            ToSynthesis::EndTurn(turn_id) => {
                short.end_turn(&turn_id).is_none_or(&mut speak)
                    && playback.send(ToPlayback::EndTurn(turn_id)).is_ok()
            }
        };
        if !open {
            // Nobody plays any more: the playback thread ended.
            return;
        }
    }
}

/// The turn whose `tts.started` was sent and not yet its `tts.ended`, with
/// its token.
type Speaking = Option<(TurnId, CancellationToken)>;

fn is_speaking(speaking: &Speaking, turn_id: &TurnId) -> bool {
    speaking
        .as_ref()
        .is_some_and(|(speaking, _)| speaking == turn_id)
}

fn play(
    mut output: Box<dyn AudioOutput>,
    from_synthesis: &Receiver<ToPlayback>,
    mut events: impl FnMut(VoiceEvent),
) {
    let mut speaking: Speaking = None;
    // The sentence of the turn speaking whose `tts.sentence` was sent.
    let mut sounding = None;
    for message in from_synthesis {
        // A stop ends the turn now, not once the synthesis thread, maybe
        // busy with the next sentence, sends something.
        if speaking
            .as_ref()
            .is_some_and(|(_, stop)| stop.is_cancelled())
        {
            end(&mut speaking, &mut events);
        }
        match message {
            ToPlayback::Wake => {}
            // Late audio of a stopped turn, or nothing to hear
            // (punctuation only): no `tts.started` for it.
            ToPlayback::Speech { speech, stop, .. }
                if stop.is_cancelled() || speech.samples.is_empty() => {}
            ToPlayback::Speech {
                turn_id,
                sentence,
                speech,
                stop,
            } => {
                if !is_speaking(&speaking, &turn_id) {
                    end(&mut speaking, &mut events);
                    events(VoiceEvent::TtsStarted {
                        turn_id: turn_id.clone(),
                    });
                    sounding = None;
                }
                // A sentence's first part: the others follow it.
                if sounding != Some(sentence) {
                    sounding = Some(sentence);
                    events(VoiceEvent::TtsSentence {
                        turn_id: turn_id.clone(),
                        index: sentence,
                    });
                }
                if let Err(error) = output.play_part(&speech, &stop) {
                    tracing::warn!(turn_id = %turn_id, %error, "cannot play a sentence");
                }
                speaking = Some((turn_id, stop));
            }
            // Also for a sentence stopped or never heard: the output drops
            // what it holds of it.
            ToPlayback::SentenceEnd(stop) => {
                if let Err(error) = output.end_sentence(&stop) {
                    tracing::warn!(%error, "cannot end a sentence");
                }
            }
            ToPlayback::EndTurn(turn_id) => {
                if is_speaking(&speaking, &turn_id) {
                    end(&mut speaking, &mut events);
                }
            }
        }
    }
    end(&mut speaking, &mut events);
}

/// Sends `tts.ended` for the turn speaking, if any.
fn end(speaking: &mut Speaking, events: &mut impl FnMut(VoiceEvent)) {
    if let Some((turn_id, _)) = speaking.take() {
        events(VoiceEvent::TtsEnded { turn_id });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{OutputError, TtsError};

    struct Silent;

    impl TtsEngine for Silent {
        fn synthesize(&mut self, _text: &str, _lang: Lang) -> Result<Speech, TtsError> {
            Ok(Speech {
                samples: Vec::new(),
                sample_rate: 16_000,
            })
        }
    }

    impl AudioOutput for Silent {
        fn play(&mut self, _speech: &Speech, _stop: &CancellationToken) -> Result<(), OutputError> {
            Ok(())
        }
    }

    /// A turn's token is forgotten at its end, stopped or not: a session of
    /// many turns keeps none.
    #[test]
    fn a_turn_is_forgotten_at_its_end() {
        let settings = SpeakerSettings {
            min_sentence_chars: 0,
        };
        let speaker = Speaker::start(
            Box::new(Silent),
            Box::new(Silent),
            &settings,
            Arc::new(crate::clock::SystemClock::start()),
            |_| {},
        )
        .unwrap();
        for turn in ["a", "b"] {
            speaker
                .speak("Une phrase.".to_owned(), TurnId::new(turn), Lang::Fr)
                .unwrap();
        }
        speaker.stop();
        assert_eq!(speaker.queue.lock().turns.len(), 2);
        speaker.end_turn(TurnId::new("a")).unwrap();
        speaker.end_turn(TurnId::new("b")).unwrap();
        assert!(speaker.queue.lock().turns.is_empty());
    }
}
