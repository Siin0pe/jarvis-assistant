//! The direct commands of a spoken request: what
//! [`DirectCommand::recognize`] finds runs here, without the model, and
//! anything else starts a turn.
//!
//! « stop » cuts the voice and the turn (EF-05); the short intent request's
//! `pause` pauses listening (EF-26); « au revoir » ends the conversation
//! (EF-27); « nouvelle conversation » closes the session and goes on
//! listening; « coupe ta voix » and « reparle » are `voice.output`;
//! « oui, relance-le » turns on again the plugin given up after its crashes;
//! « oui » and « non » answer the card the running turn waits on (ADR-0010),
//! for the calls exactly as the card shows them;
//! a « oui » the card does not take by voice is asked on screen (ADR-0030,
//! ADR-0106, ADR-0156). Any other phrase over a card is a request for the
//! model (ADR-0190).
//! A short ready-made phrase confirms what the user cannot see happen, in
//! the language they spoke.

use jarvis_protocol::{CommandError, CommandOutcome, Lang, NoticeLevel, UserInput};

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
            DirectCommand::EndSession => {
                self.end_conversation().await;
                self.confirm(Confirmation::Goodbye, lang);
            }
            DirectCommand::Yes | DirectCommand::No => {
                if command == DirectCommand::Yes
                    && (self.may_be_his_voice(&spoken).await
                        || self.began_before_the_card(&spoken).await)
                {
                    // The card stays open; the user may say it again.
                    self.confirm(self.not_taken(), lang);
                    return Handled::Here;
                }
                match self.decide_card(command, Some(&spoken)).await {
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
            // Back to rest, the conversation kept; the next request needs
            // « Jarvis ». What a plugin waited for is left. A card still waits
            // for its answer: « merci » is none, and the window stays for it.
            DirectCommand::CloseFollowUp => {
                self.forget_awaited();
                if self.open_card().await.is_none() {
                    self.listen.close_window().await;
                }
            }
            DirectCommand::NewConversation => {
                self.close_session().await;
                // Listening goes on: the confirmation is an
                // answer, so the first request needs no « Jarvis ».
                self.listen.answered().await;
                self.confirm(Confirmation::NewConversation, lang);
            }
            DirectCommand::MuteVoice => self.switch_voice(false, lang).await,
            DirectCommand::UnmuteVoice => self.switch_voice(true, lang).await,
            DirectCommand::Relaunch => {
                // No plugin waits: the words are for the model.
                if !self.relaunch(lang).await {
                    return Handled::ByTheModel;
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

    /// « oui, relance-le », said or typed: whether a plugin waited for it.
    async fn relaunch(&self, lang: Lang) -> bool {
        let relaunched = self.relaunch_apart();
        if relaunched {
            self.listen.on_activity().await;
            self.confirm(Confirmation::Relaunching, lang);
        }
        relaunched
    }

    /// « coupe ta voix » and « reparle »: `voice.output`, confirmed once
    /// the voice follows. The record runs apart: a slow disk never delays
    /// the next thing said. A turn still running here goes on; one that was
    /// being spoken was already cut by the barge-in (EF-05).
    async fn switch_voice(&self, enabled: bool, lang: Lang) {
        self.apply_voice_output(enabled).await;
        // The confirmation is an answer: a follow-up window opens. Not over
        // a running turn, whose own end opens it.
        if self.running_turn().await.is_none() {
            self.listen.answered().await;
        }
        let confirmation = if enabled {
            Confirmation::VoiceOn
        } else {
            Confirmation::VoiceOff
        };
        self.confirm(confirmation, lang);
        self.record_voice_output_apart();
    }

    /// What a typed text (`turn.submit`) does without a turn of its own.
    ///
    /// A « oui » or « non » while a turn runs answers the card the turn
    /// waits on, as when said aloud. Without a card open (one answered by
    /// its buttons already), or for a « oui » the card takes on screen only
    /// ([`SpokenAnswer::OnScreenOnly`]), it is
    /// refused with the reason, in the user's language, and the turn goes
    /// on: a new turn would cut it. A « oui, relance-le » answers a plugin's
    /// notice.
    ///
    /// `None` for any other text, or for a « oui » or « non » when no turn
    /// runs: the text is then a request.
    pub(super) async fn typed_answer(&self, text: &str) -> Option<CommandOutcome> {
        let command = DirectCommand::recognize(text)?;
        // The notice may only be shown: its answer may be typed.
        if command == DirectCommand::Relaunch {
            let lang = self.shared.lock().config.settings.language;
            return self
                .relaunch(lang)
                .await
                .then_some(CommandOutcome::Accepted);
        }
        let refused = match self.decide_card(command, None).await? {
            SpokenAnswer::Decided => return Some(CommandOutcome::Accepted),
            SpokenAnswer::OnScreenOnly => Confirmation::OnScreen,
            SpokenAnswer::NoCard => Confirmation::NoCardOpen,
        };
        let lang = self.shared.lock().config.settings.language;
        Some(CommandOutcome::Rejected {
            error: CommandError::InvalidArgument {
                reason: refused.text(lang),
            },
        })
    }

    /// Confirms a command with a ready-made phrase in `lang`: said aloud
    /// when the answers are, shown always.
    pub(super) fn confirm(&self, confirmation: Confirmation, lang: Lang) {
        self.bus.notify(
            NoticeLevel::Info,
            confirmation.text(lang),
            Delivery::as_answers(self.voice_output()),
        );
    }
}
