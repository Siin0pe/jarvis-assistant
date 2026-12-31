//! The sentence queue: one thread synthesizes, another plays, so the next
//! sentence is ready when the previous one ends (EF-04).
//!
//! ```text
//! speak / end_turn / stop ──► synthesis thread ──► playback thread ──► AudioOutput
//!                                                   (tts.started at a turn's
//!                                                    first sound, tts.sentence
//!                                                    at each sentence's,
//!                                                    tts.ended, or tts.silent
//!                                                    when none sounded)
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
//! every 10 ms, both threads drop what carries a cancelled one (a queued
//! sentence, the late audio of a synthesis under way), and `stop` wakes
//! the playback thread so that `tts.ended` does not wait for a synthesis.
//! A stopped turn keeps its cancelled token until its end: its later
//! sentences are dropped too.
//!
//! Both threads run above other programs (ADR-0032, ADR-0035), as far as
//! the system lets Jarvis without administrator rights.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::TrySendError;
use std::thread::JoinHandle;

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use parking_lot::Mutex;
use tokio_util::sync::CancellationToken;

use super::ports::{AudioOutput, Speech, TtsEngine};
use crate::channel::{self, Receiver, Sender, SyncSender};
use crate::clock::Clock;
use crate::priority::{SystemPriority, raise_voice_thread};

mod playback;

use playback::{ToPlayback, is_stale, play};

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
/// first sample of each of its sentences, and `tts.ended` when the turn is
/// over: at its [`end_turn`](Self::end_turn) or at that of a turn without a
/// sound, once the output let its last sample go, when another turn starts
/// speaking, or when [`stop`](Self::stop) cut it. `tts.silent` comes when
/// [`end_turn`](Self::end_turn) arrives for a turn that never started
/// sounding, or for one that sounded before another turn did. The voice link
/// calls `end_turn` when the core has sent the turn's last sentence.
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
        clock: Arc<dyn Clock>,
        events: impl FnMut(VoiceEvent) + Send + 'static,
    ) -> Result<Self, SpeakerError> {
        let (commands, from_core) = channel::channel(&clock);
        let (to_playback, from_synthesis) = channel::sync_channel(&clock, 1);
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
        // When this spawn fails, `to_playback` is dropped with the closure
        // and `wake` on return: the playback thread ends by itself.
        let synthesis = std::thread::Builder::new()
            .name("jarvis-tts-synthesis".to_owned())
            .spawn(move || {
                let _worker = clock.register_worker();
                raise_voice_thread(&SystemPriority);
                synthesize(engine, &from_core, &to_playback);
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
    /// A sentence of a turn that [`stop`](Self::stop) or
    /// [`stop_turn`](Self::stop_turn) silenced is dropped.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Stopped`] when the queue's threads have ended.
    pub fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), SpeakerError> {
        self.enqueue(text, turn_id, lang, None).map(drop)
    }

    /// Queues one sentence spoken only while `still_relevant` is not cancelled
    /// before playback starts (ADR-0118). Once the first sample plays, the
    /// sentence finishes unless [`stop`](Self::stop) cancels the turn.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Stopped`] when the queue's threads have ended.
    pub fn speak_while(
        &self,
        text: String,
        turn_id: TurnId,
        lang: Lang,
        still_relevant: CancellationToken,
    ) -> Result<(), SpeakerError> {
        self.enqueue(text, turn_id, lang, Some(still_relevant))
            .map(drop)
    }

    /// Queues one sentence if `turn_id` is not already silenced; returns
    /// whether the sentence was handed to synthesis (`false` when dropped for
    /// a stopped turn, so the listening thread is not told of a sentence that
    /// will never sound).
    pub(crate) fn enqueue(
        &self,
        text: String,
        turn_id: TurnId,
        lang: Lang,
        still_relevant: Option<CancellationToken>,
    ) -> Result<bool, SpeakerError> {
        let mut queue = self.queue.lock();
        if queue.commands.is_none() {
            return Err(SpeakerError::Stopped);
        }
        let generation = queue.generation.clone();
        let turn = queue.turns.entry(turn_id.clone()).or_insert_with(|| Turn {
            stop: generation.child_token(),
            sentences: 0,
        });
        if turn.stop.is_cancelled() {
            return Ok(false);
        }
        let stop = turn.stop.clone();
        let index = turn.sentences;
        turn.sentences = turn.sentences.saturating_add(1);
        queue.send(ToSynthesis::Sentence(Sentence {
            text,
            turn_id,
            lang,
            stop,
            still_relevant,
            index,
        }))?;
        Ok(true)
    }

    /// No more sentences for `turn_id`: `tts.ended` follows the turn's last
    /// sample, or `tts.silent` when the turn ended without making any sound.
    /// A turn that sounded before another turn did gets `tts.silent` too.
    /// A turn silenced by [`stop_turn`](Self::stop_turn) before any sentence
    /// reached the queue is forgotten without emitting `tts.silent`.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Stopped`] when the queue's threads have ended.
    pub fn end_turn(&self, turn_id: TurnId) -> Result<(), SpeakerError> {
        let mut queue = self.queue.lock();
        let removed = queue.turns.remove(&turn_id);
        if removed
            .as_ref()
            .is_some_and(|turn| turn.sentences == 0 && turn.stop.is_cancelled())
        {
            if queue.commands.is_none() {
                return Err(SpeakerError::Stopped);
            }
            return Ok(());
        }
        let stopped = removed.is_some_and(|turn| turn.stop.is_cancelled());
        queue.send(ToSynthesis::EndTurn { turn_id, stopped })
    }

    /// Forgets `turn_id`, silenced by [`stop_turn`](Self::stop_turn), if its
    /// [`end_turn`](Self::end_turn) did not come: the turn that speaks now
    /// goes on.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Stopped`] when the queue's threads have ended.
    pub fn release_turn(&self, turn_id: TurnId) -> Result<(), SpeakerError> {
        if self.queue.lock().turns.contains_key(&turn_id) {
            self.end_turn(turn_id)
        } else {
            Ok(())
        }
    }

    /// Stops speech within 100 ms and empties the queue (`tts.stop`, §6.1,
    /// EF-05): the sentence playing is cut, the sentences queued or being
    /// synthesized are dropped. `tts.ended` follows at once for the turn
    /// that was speaking.
    ///
    /// Every turn under way stays silent until its end: a sentence of one of
    /// them that comes after the stop (the core may have been sending it as
    /// it stopped) is dropped. A sentence of any other turn is spoken: that
    /// turn started after the stop. Use [`stop_turn`](Self::stop_turn) when
    /// interrupting a specific turn whose first sentence may still be in
    /// flight.
    pub fn stop(&self) {
        let mut queue = self.queue.lock();
        self.stop_locked(&mut queue);
    }

    /// Stops speech as [`stop`](Self::stop) does, and marks `turn_id`
    /// silenced until its [`end_turn`](Self::end_turn), even when its very
    /// first sentence has not reached the queue yet (ADR-0165).
    pub fn stop_turn(&self, turn_id: TurnId) {
        let mut queue = self.queue.lock();
        self.stop_locked(&mut queue);
        queue
            .turns
            .entry(turn_id)
            .and_modify(|turn| turn.stop.cancel())
            .or_insert_with(|| {
                let stop = CancellationToken::new();
                stop.cancel();
                Turn { stop, sentences: 0 }
            });
    }

    fn stop_locked(&self, queue: &mut Queue) {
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

/// One sentence to speak.
#[derive(Debug)]
struct Sentence {
    text: String,
    turn_id: TurnId,
    lang: Lang,
    /// Its turn's token: cancelled by a stop, it drops the sentence wherever
    /// it is, and cuts it while it plays.
    stop: CancellationToken,
    /// Optional relevance token for a wait announcement (ADR-0118): when
    /// cancelled before playback begins, the sentence is dropped without
    /// cutting speech that has already started.
    still_relevant: Option<CancellationToken>,
    /// Its index in its turn, in the order the speaker took them.
    index: u32,
}

enum ToSynthesis {
    Sentence(Sentence),
    EndTurn { turn_id: TurnId, stopped: bool },
}

fn synthesize(
    mut engine: Box<dyn TtsEngine>,
    commands: &Receiver<ToSynthesis>,
    playback: &SyncSender<ToPlayback>,
) {
    let mut speak = |mut sentence: Sentence| {
        // Blank, stopped or stale before synthesis starts: never synthesized.
        if sentence.text.trim().is_empty()
            || sentence.stop.is_cancelled()
            || is_stale(sentence.still_relevant.as_ref())
        {
            return true;
        }
        // Each part plays as soon as it is computed; a voice that
        // cannot stream gives the whole sentence as one part.
        let mut open = true;
        let mut sent_any = false;
        let mut send = |speech: Speech| {
            if speech.samples.is_empty() {
                return true;
            }
            // If a wait announcement became stale before its first audio part
            // even reached playback, drop it without starting it.
            if !sent_any && is_stale(sentence.still_relevant.as_ref()) {
                return false;
            }
            sent_any = true;
            open = playback
                .send(ToPlayback::Speech {
                    turn_id: sentence.turn_id.clone(),
                    sentence: sentence.index,
                    speech,
                    stop: sentence.stop.clone(),
                    still_relevant: sentence.still_relevant.take(),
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
        if !sent_any {
            return open;
        }
        open && playback
            .send(ToPlayback::SentenceEnd(sentence.stop))
            .is_ok()
    };
    for command in commands.iter() {
        let open = match command {
            ToSynthesis::Sentence(sentence) => speak(sentence),
            ToSynthesis::EndTurn { turn_id, stopped } => playback
                .send(ToPlayback::EndTurn { turn_id, stopped })
                .is_ok(),
        };
        if !open {
            // Nobody plays any more: the playback thread ended.
            return;
        }
    }
}

#[cfg(test)]
mod tests;
