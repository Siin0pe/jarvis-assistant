//! The direct commands of a spoken request: what
//! [`DirectCommand::recognize`] finds runs here, without the model, and
//! anything else starts a turn.
//!
//! « stop » cuts the voice and the turn (EF-05); the short intent request's
//! `pause` pauses listening (EF-26);
//! « oui » and « non » answer the card the running turn waits on (ADR-0010),
//! for the calls exactly as the card shows them;
//! a « oui » the card does not take by voice is asked on screen (ADR-0030,
//! ADR-0106, ADR-0156). Any other phrase over a card is a request for the
//! model (ADR-0190), and so is any text typed.
//! A short ready-made phrase says what the user cannot see happen, in the
//! language they spoke.

use jarvis_protocol::{Lang, NoticeLevel, UserInput};

use super::Orchestrator;
use super::confirmation::Confirmation;
use super::ports::SpokenAnswer;
use super::spoken::{Spoken, SpokenAt};
use crate::DirectCommand;
use crate::events::Delivery;

/// Who handles a spoken request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handled {
    /// A direct command, run without the model.
    Here,
    /// The model: a turn starts.
    ByTheModel,
}

impl Orchestrator {
    /// A request said in `lang`: a direct command runs at once, anything
    /// else goes to the model.
    pub(super) async fn on_said(&self, text: String, lang: Lang, at: SpokenAt) {
        let handled = match DirectCommand::recognize(&text) {
            None => Handled::ByTheModel,
            Some(command) => {
                // Never the transcript: it is what the user said (ENF-10).
                tracing::debug!(?command, "direct command");
                self.run(command, lang, Spoken::of(&text, at)).await
            }
        };
        if handled == Handled::ByTheModel {
            // As a typed request (`turn.submit`): a model that cannot answer
            // starts no turn, which would only fail.
            if self.model_ready().is_err() {
                self.confirm(Confirmation::ModelNotReady, lang);
                return;
            }
            let started = self.start(UserInput::Voice { text, lang }, Some(at)).await;
            // Its one refusal: an update is being installed.
            if started.is_err() {
                self.confirm(Confirmation::UpdateInstalling, lang);
            }
        }
    }

    /// The rest of the last request, said in `lang` outside the
    /// listening window.
    pub(super) async fn on_rest(&self, text: String, lang: Lang, at: SpokenAt) {
        if self.model_ready().is_err() {
            self.confirm(Confirmation::ModelNotReady, lang);
            return;
        }
        let started = self.start_rest(UserInput::Voice { text, lang }, at).await;
        // Its one refusal: an update is being installed.
        if started.is_err() {
            self.confirm(Confirmation::UpdateInstalling, lang);
        }
    }

    /// Runs `command`, `spoken` in `lang`, or says that the model handles it.
    async fn run(&self, command: DirectCommand, lang: Lang, spoken: Spoken) -> Handled {
        match command {
            // Never sent to the model: it would answer « stop » with a
            // sentence.
            DirectCommand::Interrupt => self.interrupt_said(spoken.at.end_ms).await,
            DirectCommand::Yes | DirectCommand::No => {
                if command == DirectCommand::Yes
                    && (self.may_be_his_voice(&spoken).await
                        || self.began_before_the_card(&spoken).await)
                {
                    // The card stays open; the user may say it again.
                    self.confirm(self.not_taken(), lang);
                    return Handled::Here;
                }
                match self.decide_card(command, &spoken).await {
                    // No turn runs: « oui » answers what Jarvis asked, the
                    // model reads it.
                    None => {
                        return Handled::ByTheModel;
                    }
                    Some(SpokenAnswer::Decided) => {}
                    Some(SpokenAnswer::OnScreenOnly) => {
                        self.confirm(Confirmation::OnScreen, lang);
                    }
                    // A card answered already, or the next one not open yet:
                    // a new turn would cut the running one and its approved
                    // calls.
                    Some(SpokenAnswer::NoCard) => {
                        tracing::debug!("yes or no while a turn runs with no card: ignored");
                    }
                }
            }
        }
        Handled::Here
    }

    /// « pause », said through the short intent request or the model's
    /// `listen.pause`: listening pauses, the turn that runs goes on.
    pub(super) async fn pause(&self, lang: Lang) {
        self.forget_awaited();
        self.listen.pause().await;
        self.confirm(Confirmation::Paused, lang);
    }

    /// Answers with a ready-made phrase in `lang`: said aloud
    /// when the answers are, shown always.
    pub(super) fn confirm(&self, confirmation: Confirmation, lang: Lang) {
        self.bus.notify(
            NoticeLevel::Info,
            confirmation.text(lang),
            Delivery::as_answers(self.voice_output()),
        );
    }
}
