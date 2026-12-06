//! The direct commands of a spoken request (JAR-114): what
//! [`DirectCommand::recognize`] finds runs here, without the model, and
//! anything else starts a turn.
//!
//! « stop » cuts the voice and the turn (EF-05); « pause » pauses listening
//! (EF-26); « au revoir » ends the conversation (EF-27); « répète » says the
//! last answer again; « plus court » starts a turn that asks the model for a
//! shorter version of it; « oui » and « non » answer the card the running
//! turn waits on (ADR-0010), for the calls exactly as the card shows them.
//! A short ready-made phrase confirms what the user cannot see happen, in
//! the language they spoke.

use jarvis_protocol::{Lang, NoticeLevel, UserDecision, UserInput};

use super::Orchestrator;
use super::speech::SpeechFilter;
use crate::DirectCommand;
use crate::events::Delivery;
use crate::sentence::SentenceSplitter;

/// What the model reads, in the system prompt, of a turn started by « plus
/// court »: the user's words stay the request.
pub(super) const SHORTER: &str = "The user asks for a shorter version of your last answer: \
     say it again in one or two short sentences, without anything new.";

/// A ready-made phrase that confirms a direct command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Confirmation {
    /// « pause »: listening stopped, the conversation is kept.
    Paused,
    /// « au revoir »: the conversation ended.
    Goodbye,
    /// « répète » or « plus court » before any answer.
    NothingSaid,
}

impl Confirmation {
    fn text(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::Paused, Lang::Fr) => "Je me mets en pause.",
            (Self::Paused, Lang::En) => "Pausing.",
            (Self::Goodbye, Lang::Fr) => "Au revoir.",
            (Self::Goodbye, Lang::En) => "Goodbye.",
            (Self::NothingSaid, Lang::Fr) => "Je n'ai encore rien répondu.",
            (Self::NothingSaid, Lang::En) => "I haven't answered anything yet.",
        }
    }
}

impl Orchestrator {
    /// A request said in `lang`, its speech ended at `speech_end_ms`: a
    /// direct command runs at once, anything else goes to the model.
    pub(super) async fn on_said(&self, text: String, lang: Lang, speech_end_ms: u64) {
        let request = |text| UserInput::Voice { text, lang };
        let Some(command) = DirectCommand::recognize(&text) else {
            self.start(request(text), Some(speech_end_ms)).await;
            return;
        };
        // Never the transcript: it is what the user said (ENF-10).
        tracing::debug!(?command, "direct command");
        match command {
            // Never sent to the model: it would answer « stop » with a
            // sentence.
            DirectCommand::Interrupt => self.interrupt_current().await,
            DirectCommand::Pause => {
                self.listen.pause().await;
                self.confirm(Confirmation::Paused, lang);
            }
            DirectCommand::EndSession => {
                self.end_conversation().await;
                self.confirm(Confirmation::Goodbye, lang);
            }
            DirectCommand::Repeat => self.repeat(lang).await,
            DirectCommand::Shorter => {
                if self.shared.lock().session.last_answer().is_some() {
                    self.start_with(request(text), Some(speech_end_ms), vec![SHORTER.to_owned()])
                        .await;
                } else {
                    self.confirm(Confirmation::NothingSaid, lang);
                }
            }
            DirectCommand::Yes | DirectCommand::No => {
                let decision = if command == DirectCommand::Yes {
                    UserDecision::AllowOnce
                } else {
                    UserDecision::Deny
                };
                // With no card open, « oui » answers what Jarvis asked: the
                // model reads it.
                if !self.decide_card(decision).await {
                    self.start(request(text), Some(speech_end_ms)).await;
                }
            }
            // The follow-up window it closes is JAR-107's: until then, the
            // model reads it.
            DirectCommand::CloseFollowUp => {
                self.start(request(text), Some(speech_end_ms)).await;
            }
        }
    }

    /// Answers the card the running turn waits on; `false` when there is
    /// none.
    async fn decide_card(&self, decision: UserDecision) -> bool {
        let running = self.running.lock().await;
        let decided = running
            .as_ref()
            .is_some_and(|current| self.cards.decide_open(&current.turn_id, decision));
        if decided {
            self.listen.on_activity();
        }
        decided
    }

    /// Says the last answer again, in its own language, after cutting what
    /// runs. With the voice off, shows it again instead.
    async fn repeat(&self, lang: Lang) {
        self.interrupt_current().await;
        let Some(turn) = self.shared.lock().session.last_answer() else {
            self.confirm(Confirmation::NothingSaid, lang);
            return;
        };
        self.listen.on_activity();
        if !self.voice_output() {
            self.bus
                .notify(NoticeLevel::Info, turn.output.clone(), Delivery::Shown);
            return;
        }
        let mut splitter = SentenceSplitter::new();
        let mut sentences = splitter.feed(&turn.output);
        sentences.extend(splitter.flush());
        let mut filter = SpeechFilter::default();
        for text in sentences.iter().filter_map(|s| filter.speakable(s)) {
            if let Err(err) = self.voice.speak(text, turn.id.clone(), turn.lang).await {
                tracing::warn!(turn_id = %turn.id.as_str(), error = %err, "cannot repeat the answer");
                return;
            }
        }
    }

    /// Confirms a command with a ready-made phrase in `lang`: said aloud
    /// when the answers are, shown always.
    fn confirm(&self, confirmation: Confirmation, lang: Lang) {
        let delivery = if self.voice_output() {
            Delivery::Spoken
        } else {
            Delivery::Shown
        };
        self.bus.notify(
            NoticeLevel::Info,
            confirmation.text(lang).to_owned(),
            delivery,
        );
    }
}
