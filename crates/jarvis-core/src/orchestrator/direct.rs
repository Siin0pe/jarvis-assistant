//! The direct commands of a spoken request: what
//! [`DirectCommand::recognize`] finds runs here, without the model, and
//! anything else starts a turn.
//!
//! « stop » cuts the voice and the turn (EF-05); « pause » pauses listening
//! (EF-26); « au revoir » ends the conversation (EF-27); « répète » says the
//! last answer again; « plus court » starts a turn that asks the model for a
//! shorter version of it; « nouvelle conversation » closes the session and
//! goes on listening; « coupe ta voix » and « reparle » are `voice.output`;
//! « oui, relance-le » turns on again the plugin given up after
//! its crashes; « tu es là ? » is answered « Oui, je suis là. »; « oui » and « non » answer the card the running
//! turn waits on (ADR-0010), for the calls exactly as the card shows them;
//! a « oui » to a card that names untrusted sources is asked on screen
//! unless the card takes it once its step is heard (ADR-0030, ADR-0106).
//! A short ready-made phrase confirms what the user cannot see happen, in
//! the language they spoke.

mod spelling;

use std::sync::Arc;

use jarvis_protocol::{
    CommandError, CommandOutcome, Lang, NoticeLevel, TurnId, UserDecision, UserInput,
};
use uuid::Uuid;

use super::Orchestrator;
use super::confirmation::Confirmation;
use super::ports::SpokenAnswer;
use super::speech::SpeechFilter;
use super::tool_names::ToolNames;
use crate::DirectCommand;
use crate::events::Delivery;
use crate::sentence::SentenceSplitter;

/// What the model reads, in the system prompt, of a turn started by « plus
/// court »: the user's words stay the request.
pub(super) const SHORTER: &str = "The user asks for a shorter version of your last answer: \
     say it again in one or two short sentences, without anything new.";

/// Guidance specific to a single voice turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Guidance {
    Shorter,
    Spelling,
    Weather,
}

impl Guidance {
    pub(super) fn prompt(self, answered: bool) -> Option<&'static str> {
        match self {
            Self::Shorter => answered.then_some(SHORTER),
            Self::Spelling => Some(
                "Use the exact spelling. Answer directly in one short sentence, noting any uncertainty.",
            ),
            Self::Weather => Some(
                "For current weather call websearch.search with query 'weather: CITY'. For a country ask which city. Never guess current conditions.",
            ),
        }
    }
}

/// Who handles a spoken request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Handled {
    /// A direct command, run without the model.
    Here,
    /// The model: a turn starts, with the instruction it adds to the
    /// system prompt, if any.
    ByTheModel(Option<Guidance>),
}

impl Orchestrator {
    /// A request said in `lang`, its speech ended at `speech_end_ms`: a
    /// direct command runs at once, anything else goes to the model.
    pub(super) async fn on_said(
        &self,
        text: String,
        lang: Lang,
        speech_end_ms: jarvis_protocol::Timestamp,
    ) {
        let handled = match DirectCommand::recognize(&text) {
            None => Handled::ByTheModel(None),
            Some(command) => {
                // Never the transcript: it is what the user said (ENF-10).
                tracing::debug!(?command, "direct command");
                self.run(command, lang, speech_end_ms).await
            }
        };
        if let Handled::ByTheModel(instruction) = handled {
            // As a typed request (`turn.submit`): a model that cannot answer
            // starts no turn, which would only fail.
            if self.model_ready().is_err() {
                self.confirm(Confirmation::ModelNotReady, lang);
                return;
            }
            let mut instruction = instruction;
            let mut text = text;
            if lang == Lang::Fr && instruction.is_none() {
                let lower = text.to_lowercase();
                if let Some(corrected) = spelling::spelled_name(&lower) {
                    text = corrected;
                    instruction = Some(Guidance::Spelling);
                } else if lower.contains("quel temps")
                    || lower.contains("météo")
                    || lower.contains("meteo")
                {
                    instruction = Some(Guidance::Weather);
                }
            }
            self.start_with(
                UserInput::Voice { text, lang },
                Some(speech_end_ms),
                instruction,
                None,
            )
            .await;
        }
    }

    /// Runs `command`, said in `lang` with its speech ended at
    /// `speech_end_ms`, or says that the model handles it.
    async fn run(
        &self,
        command: DirectCommand,
        lang: Lang,
        speech_end_ms: jarvis_protocol::Timestamp,
    ) -> Handled {
        match command {
            // Never sent to the model: it would answer « stop » with a
            // sentence.
            DirectCommand::Interrupt => self.interrupt_said(speech_end_ms).await,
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
                if self.shared.lock().session.has_answer() {
                    return Handled::ByTheModel(Some(Guidance::Shorter));
                }
                self.confirm(Confirmation::NothingSaid, lang);
            }
            DirectCommand::Yes | DirectCommand::No => {
                let Some(decision) = card_decision(command) else {
                    return Handled::Here;
                };
                match self.decide_card(decision).await {
                    // No turn runs: « oui » answers what Jarvis asked, the
                    // model reads it.
                    None => return Handled::ByTheModel(None),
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
            // « Jarvis ».
            DirectCommand::CloseFollowUp => self.listen.close_window().await,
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
                    return Handled::ByTheModel(None);
                }
            }
            DirectCommand::Presence => {
                // The answer is an exchange: a follow-up window opens. Not
                // over a running turn, whose own end opens it.
                if self.running_turn().await.is_none() {
                    self.listen.answered().await;
                }
                self.confirm(Confirmation::Here, lang);
            }
        }
        Handled::Here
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

    /// A typed « oui » or « non » (`turn.submit`) while a turn runs: it
    /// answers the card the turn waits on, as when said aloud.
    /// Without a card open (one answered by its buttons already), or for a
    /// « oui » the card takes on screen only (ADR-0106: the card's buttons
    /// show its untrusted sources), it is refused with the reason, in the user's
    /// language, and the turn goes on: a new turn would cut it. `None` for
    /// any other text, or when no turn runs: the text is then a request. A
    /// typed « oui, relance-le » answers a plugin's notice.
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
        let decision = card_decision(command)?;
        let refused = match self.decide_card(decision).await? {
            SpokenAnswer::Decided => return Some(CommandOutcome::Accepted),
            SpokenAnswer::OnScreenOnly => Confirmation::OnScreen,
            SpokenAnswer::NoCard => Confirmation::NoCardOpen,
        };
        let lang = self.shared.lock().config.settings.language;
        Some(CommandOutcome::Rejected {
            error: CommandError::InvalidArgument {
                reason: refused.text(lang).to_owned(),
            },
        })
    }

    /// Answers the card the running turn waits on; `None` when no turn
    /// runs.
    async fn decide_card(&self, decision: UserDecision) -> Option<SpokenAnswer> {
        let turn_id = self.running_turn().await?;
        let heard = self.shared.lock().heard_plans(&turn_id);
        let answer = self.cards.decide_open(&turn_id, decision, &heard);
        if answer == SpokenAnswer::Decided {
            self.listen.on_activity().await;
        }
        Some(answer)
    }

    /// Says the last answer again, in its own language. A running turn is
    /// left alone: the request it answers, or the card it waits on, would be
    /// lost. With the voice off, shows the answer again instead.
    ///
    /// The speech is spoken under an id of its own and ended under that id
    /// ([`VoiceLink::end_turn`](jarvis_protocol::VoiceLink::end_turn)): the
    /// voice then reports its `tts.ended`, which clears `speech.state` and
    /// opens the follow-up window like any other answer.
    async fn repeat(&self, lang: Lang) {
        if self.running_turn().await.is_some() {
            self.confirm(Confirmation::StillAnswering, lang);
            return;
        }
        let Some(turn) = self.shared.lock().session.last_answer() else {
            self.confirm(Confirmation::NothingSaid, lang);
            return;
        };
        self.listen.on_activity().await;
        if !self.voice_output() {
            self.bus
                .notify(NoticeLevel::Info, turn.output.clone(), Delivery::Shown);
            return;
        }
        let mut splitter = SentenceSplitter::new();
        let mut sentences = splitter.feed(&turn.output);
        sentences.extend(splitter.flush());
        // Its own id, not the answer's: a « stop » that cut the answer
        // leaves the voice silent for that turn, and its first word heard
        // (ENF-01) is never this one.
        let speech_id = TurnId::new(Uuid::now_v7().to_string());
        self.voice.stop().await;
        let names = ToolNames::new(&self.plugins.spoken_tools(), turn.lang);
        let mut filter = SpeechFilter::new(Arc::new(names));
        let mut spoke = false;
        for text in sentences.iter().filter_map(|s| filter.speakable(s)) {
            if let Err(err) = self.voice.speak(text, speech_id.clone(), turn.lang).await {
                tracing::warn!(turn_id = %turn.id.as_str(), error = %err, "cannot repeat the answer");
                break;
            }
            spoke = true;
        }
        // The voice is told that no more sentences come, as a turn tells it:
        // without that end, it never sends `tts.ended`, so the HUD keeps
        // `speech.state` on and the automatic pause stays held.
        if spoke {
            self.voice.end_turn(speech_id).await;
        }
    }

    /// Confirms a command with a ready-made phrase in `lang`: said aloud
    /// when the answers are, shown always.
    fn confirm(&self, confirmation: Confirmation, lang: Lang) {
        self.bus.notify(
            NoticeLevel::Info,
            confirmation.text(lang).to_owned(),
            Delivery::as_answers(self.voice_output()),
        );
    }
}

/// The answer to a card that « oui » or « non » gives, said or typed; `None`
/// for any other command.
fn card_decision(command: DirectCommand) -> Option<UserDecision> {
    match command {
        DirectCommand::Yes => Some(UserDecision::AllowOnce),
        DirectCommand::No => Some(UserDecision::Deny),
        DirectCommand::Interrupt
        | DirectCommand::CloseFollowUp
        | DirectCommand::Pause
        | DirectCommand::EndSession
        | DirectCommand::Repeat
        | DirectCommand::Shorter
        | DirectCommand::NewConversation
        | DirectCommand::MuteVoice
        | DirectCommand::UnmuteVoice
        | DirectCommand::Relaunch
        | DirectCommand::Presence => None,
    }
}
