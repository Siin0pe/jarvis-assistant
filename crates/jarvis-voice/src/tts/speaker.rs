//! The sentence queue: one thread synthesizes, another plays, so the next
//! sentence is ready when the previous one ends (EF-04).
//!
//! ```text
//! speak / end_turn ──► synthesis thread ──► playback thread ──► AudioOutput
//!                      (joins short          (tts.started at a turn's
//!                       sentences)            first sound, tts.ended)
//! ```
//!
//! Each message carries its turn, and the channels keep their order: a
//! turn's end reaches the playback thread after the last of its sentences.
//! The playback channel holds one sentence: synthesis stays one sentence
//! ahead, never the whole answer. Stopping (JAR-101) and the voice cut
//! (JAR-102) give each generation of sentences its own child of the
//! speaker's [`CancellationToken`], carried by these messages: a stop
//! cancels the current one, which the output checks, and both threads drop
//! a message whose token is cancelled.

use std::sync::mpsc::{self, Receiver, Sender, SyncSender};
use std::thread::JoinHandle;

use jarvis_protocol::{Lang, TurnId, VoiceEvent};
use tokio_util::sync::CancellationToken;

use super::ports::{AudioOutput, Speech, TtsEngine};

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
/// was handed to the output and [`end_turn`](Self::end_turn) is called, or
/// when another turn starts speaking. A sentence held because it is short
/// waits for `end_turn`: the voice link calls it when the core has sent the
/// turn's last sentence (JAR-16).
///
/// Dropping the speaker stops the sound, drops the sentences not yet
/// synthesized and waits for its threads (and for a synthesis in progress).
#[derive(Debug)]
pub struct Speaker {
    /// `None` only while dropping: closing it ends the threads.
    commands: Option<Sender<ToSynthesis>>,
    stop: CancellationToken,
    threads: Vec<JoinHandle<()>>,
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
        let stop = CancellationToken::new();
        let (commands, from_core) = mpsc::channel();
        let (to_playback, from_synthesis) = mpsc::sync_channel(1);
        let playback = {
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("jarvis-tts-playback".to_owned())
                .spawn(move || play(output, &from_synthesis, &stop, events))
                .map_err(SpeakerError::Spawn)?
        };
        let short = ShortSentences::new(settings.min_sentence_chars);
        // When this spawn fails, `to_playback` is dropped with the closure:
        // the playback thread ends by itself.
        let synthesis = {
            let stop = stop.clone();
            std::thread::Builder::new()
                .name("jarvis-tts-synthesis".to_owned())
                .spawn(move || synthesize(engine, &from_core, &to_playback, &stop, short))
                .map_err(SpeakerError::Spawn)?
        };
        Ok(Self {
            commands: Some(commands),
            stop,
            threads: vec![synthesis, playback],
        })
    }

    /// Queues one sentence of `turn_id`'s answer (`tts.speak`), spoken with
    /// the voice of `lang`. A sentence of a new turn ends the previous one.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Stopped`] when the queue's threads have ended.
    pub fn speak(&self, text: String, turn_id: TurnId, lang: Lang) -> Result<(), SpeakerError> {
        self.send(ToSynthesis::Sentence(Sentence {
            text,
            turn_id,
            lang,
        }))
    }

    /// No more sentences for `turn_id`: a sentence held because it is short
    /// is spoken, and `tts.ended` follows the turn's last sample.
    ///
    /// # Errors
    ///
    /// [`SpeakerError::Stopped`] when the queue's threads have ended.
    pub fn end_turn(&self, turn_id: TurnId) -> Result<(), SpeakerError> {
        self.send(ToSynthesis::EndTurn(turn_id))
    }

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
        self.stop.cancel();
        // Closing the channel ends the synthesis thread, which closes the
        // playback thread's.
        self.commands = None;
        for thread in self.threads.drain(..) {
            if thread.join().is_err() {
                tracing::error!("a speech thread panicked");
            }
        }
    }
}

/// One sentence to speak.
#[derive(Debug, PartialEq)]
struct Sentence {
    text: String,
    turn_id: TurnId,
    lang: Lang,
}

enum ToSynthesis {
    Sentence(Sentence),
    EndTurn(TurnId),
}

enum ToPlayback {
    Speech { turn_id: TurnId, speech: Speech },
    EndTurn(TurnId),
}

fn synthesize(
    mut engine: Box<dyn TtsEngine>,
    commands: &Receiver<ToSynthesis>,
    playback: &SyncSender<ToPlayback>,
    stop: &CancellationToken,
    mut short: ShortSentences,
) {
    let mut speak = |sentence: Sentence| {
        // Stopped: what is still queued is never heard, so not synthesized.
        if stop.is_cancelled() {
            return false;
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
            })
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
            // Stopped, or nobody plays any more: the playback thread ended.
            return;
        }
    }
}

fn play(
    mut output: Box<dyn AudioOutput>,
    from_synthesis: &Receiver<ToPlayback>,
    stop: &CancellationToken,
    mut events: impl FnMut(VoiceEvent),
) {
    // The turn whose `tts.started` was sent and not yet its `tts.ended`.
    let mut speaking: Option<TurnId> = None;
    for message in from_synthesis {
        if stop.is_cancelled() {
            break;
        }
        match message {
            // Nothing to hear (punctuation only): no `tts.started` for it.
            ToPlayback::Speech { speech, .. } if speech.samples.is_empty() => {}
            ToPlayback::Speech { turn_id, speech } => {
                if speaking.as_ref() != Some(&turn_id) {
                    end(&mut speaking, &mut events);
                    events(VoiceEvent::TtsStarted {
                        turn_id: turn_id.clone(),
                    });
                    speaking = Some(turn_id.clone());
                }
                if let Err(error) = output.play(&speech, stop) {
                    tracing::warn!(turn_id = %turn_id, %error, "cannot play a sentence");
                }
            }
            ToPlayback::EndTurn(turn_id) => {
                if speaking.as_ref() == Some(&turn_id) {
                    end(&mut speaking, &mut events);
                }
            }
        }
    }
    end(&mut speaking, &mut events);
}

/// Sends `tts.ended` for the turn speaking, if any.
fn end(speaking: &mut Option<TurnId>, events: &mut impl FnMut(VoiceEvent)) {
    if let Some(turn_id) = speaking.take() {
        events(VoiceEvent::TtsEnded { turn_id });
    }
}

/// Holds a short sentence until the next one of its turn comes, then joins
/// them.
#[derive(Debug)]
struct ShortSentences {
    min_chars: usize,
    held: Option<Sentence>,
}

impl ShortSentences {
    fn new(min_chars: usize) -> Self {
        Self {
            min_chars,
            held: None,
        }
    }

    /// The sentences ready to synthesize, in order, once `sentence` is in.
    fn push(&mut self, sentence: Sentence) -> Vec<Sentence> {
        if sentence.text.trim().is_empty() {
            return Vec::new();
        }
        let mut ready = Vec::new();
        let sentence = match self.held.take() {
            // Joined with a space: the core cut the text after a sentence's
            // end and trimmed it.
            Some(held) if held.turn_id == sentence.turn_id && held.lang == sentence.lang => {
                Sentence {
                    text: format!("{} {}", held.text, sentence.text),
                    ..sentence
                }
            }
            // Another turn or language: the held one goes alone, first.
            Some(held) => {
                ready.push(held);
                sentence
            }
            None => sentence,
        };
        if sentence.text.trim().chars().count() < self.min_chars {
            self.held = Some(sentence);
        } else {
            ready.push(sentence);
        }
        ready
    }

    /// The held sentence of `turn_id`, which no next sentence will join.
    fn end_turn(&mut self, turn_id: &TurnId) -> Option<Sentence> {
        self.held.take_if(|held| &held.turn_id == turn_id)
    }
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn sentence(text: &str, turn: &str, lang: Lang) -> Sentence {
        Sentence {
            text: text.to_owned(),
            turn_id: TurnId::new(turn),
            lang,
        }
    }

    fn texts(sentences: &[Sentence]) -> Vec<&str> {
        sentences.iter().map(|s| s.text.as_str()).collect()
    }

    const NOTHING: [&str; 0] = [];

    #[test]
    fn a_long_sentence_goes_at_once() {
        let mut short = ShortSentences::new(10);
        let ready = short.push(sentence("Il fait beau à Paris.", "a", Lang::Fr));
        assert_eq!(texts(&ready), ["Il fait beau à Paris."]);
    }

    #[test]
    fn a_short_sentence_waits_and_joins_the_next() {
        // « Oui. Bien. » is 10 characters.
        let mut short = ShortSentences::new(12);
        assert_eq!(texts(&short.push(sentence("Oui.", "a", Lang::Fr))), NOTHING);
        assert_eq!(
            texts(&short.push(sentence("Bien.", "a", Lang::Fr))),
            NOTHING
        );
        let ready = short.push(sentence("Je regarde ça.", "a", Lang::Fr));
        assert_eq!(texts(&ready), ["Oui. Bien. Je regarde ça."]);
        assert_eq!(short.end_turn(&TurnId::new("a")), None);
    }

    #[test]
    fn the_last_short_sentence_goes_at_the_end_of_its_turn() {
        let mut short = ShortSentences::new(10);
        assert_eq!(
            texts(&short.push(sentence("Voilà.", "a", Lang::Fr))),
            NOTHING
        );
        assert_eq!(short.end_turn(&TurnId::new("b")), None, "another turn");
        assert_eq!(
            short.end_turn(&TurnId::new("a")),
            Some(sentence("Voilà.", "a", Lang::Fr))
        );
    }

    #[test]
    fn a_short_sentence_never_joins_another_turn_or_language() {
        let mut short = ShortSentences::new(10);
        assert_eq!(texts(&short.push(sentence("Oui.", "a", Lang::Fr))), NOTHING);
        let ready = short.push(sentence("A new answer here.", "b", Lang::En));
        assert_eq!(texts(&ready), ["Oui.", "A new answer here."]);
        assert_eq!(texts(&short.push(sentence("Yes.", "b", Lang::En))), NOTHING);
        let ready = short.push(sentence("Une autre langue.", "b", Lang::Fr));
        assert_eq!(texts(&ready), ["Yes.", "Une autre langue."]);
        assert_eq!(ready[0].lang, Lang::En);
    }

    #[test]
    fn a_blank_sentence_is_dropped() {
        let mut short = ShortSentences::new(0);
        assert_eq!(texts(&short.push(sentence(" \n", "a", Lang::Fr))), NOTHING);
        assert_eq!(short.end_turn(&TurnId::new("a")), None);
    }

    #[test]
    fn counts_characters_not_bytes() {
        // 9 characters, 13 bytes.
        let mut short = ShortSentences::new(10);
        assert_eq!(
            texts(&short.push(sentence("Ça été ?", "a", Lang::Fr))),
            NOTHING
        );
        let mut short = ShortSentences::new(9);
        assert_eq!(short.push(sentence("Ça été ?!", "a", Lang::Fr)).len(), 1);
    }

    proptest! {
        /// Whatever the threshold, every word is spoken once, in order, and
        /// only the turn's end may leave a sentence shorter than it.
        #[test]
        fn every_word_is_spoken_once_in_order(
            words in prop::collection::vec("[a-zà-ÿ]{1,12}", 1..20),
            min_chars in 0_usize..40,
        ) {
            let mut short = ShortSentences::new(min_chars);
            let mut spoken = Vec::new();
            for word in &words {
                spoken.extend(short.push(sentence(word, "a", Lang::Fr)));
            }
            let pushed = spoken.len();
            spoken.extend(short.end_turn(&TurnId::new("a")));
            for (index, said) in spoken.iter().enumerate() {
                prop_assert!(
                    index >= pushed || said.text.chars().count() >= min_chars,
                    "{:?} spoken before the end", said.text
                );
            }
            let joined: Vec<String> = spoken.iter().map(|s| s.text.clone()).collect();
            prop_assert_eq!(joined.join(" "), words.join(" "));
        }
    }
}
