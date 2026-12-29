//! The card the running turn waits on, answered in words, said or typed
//! (ADR-0106, ADR-0157).

use jarvis_protocol::{Lang, ToolPlan, UserDecision};

use super::Orchestrator;
use super::confirmation::Confirmation;
use super::ports::SpokenAnswer;
use super::spoken::Spoken;
use crate::DirectCommand;
use crate::agent::MAX_ARGUMENTS;
use crate::direct_command::{Refusal, StepVerb, only_does};

/// Introduces, to the model, the calls of the card its request closed: no
/// history holds them, as none ran.
const CARD_LEFT: &str = "A confirmation card was waiting for the user's answer when they said \
     or typed this. It is closed and none of its calls ran. Only if they ask to change one, make \
     it again with the change: Jarvis asks them to confirm it. The card's calls:";

/// Follows a call of [`CARD_LEFT`] whose arguments are left out.
const NOT_SHOWN: &str = " (arguments not shown: never guess them)";

/// What the model reads with a request that closes the card of `plan`:
/// [`CARD_LEFT`], then the calls that asked. `None` for a plan that follows
/// text from outside (ADR-0030): made again in a turn that read none of it,
/// a step could run without the card it had. A call's arguments are left out
/// past [`MAX_ARGUMENTS`] in all, or when they hold an « @ »: an address read
/// here would count as given by the user (`agent/given/people.rs`).
fn card_left(plan: &ToolPlan) -> Option<String> {
    if !plan.untrusted_sources.is_empty() {
        return None;
    }
    let mut left = MAX_ARGUMENTS;
    let mut context = CARD_LEFT.to_owned();
    for planned in plan.calls.iter().filter(|planned| planned.needs_validation) {
        context.extend(["\n- ", planned.call.tool.as_str()]);
        let arguments = planned.call.arguments.to_string();
        match left.checked_sub(arguments.len()) {
            Some(rest) if !arguments.contains('@') => {
                left = rest;
                context.extend([" ", arguments.as_str()]);
            }
            _ => context.push_str(NOT_SHOWN),
        }
    }
    Some(context)
}

impl Orchestrator {
    /// [`card_left`] of the open card, read before its turn is stopped,
    /// which closes it.
    pub(super) fn closing_card(&self) -> Option<String> {
        self.cards
            .pending()
            .first()
            .and_then(|open| card_left(&open.plan))
    }

    /// The plan of the card the running turn waits on, if any. The cards
    /// come first: asked for while a turn is being ended, the running turn
    /// makes its caller wait, and the voice's next events behind it.
    pub(super) async fn open_card(&self) -> Option<ToolPlan> {
        let card = self.cards.pending().into_iter().next()?;
        self.running_turn().await.map(|_| card.plan)
    }

    /// What `text` accepts of the open card though it is no command without
    /// one: « d'accord », or « supprime-le » over a card that asks for just
    /// that. `None` with no card open.
    pub(super) async fn agreement(&self, text: &str) -> Option<DirectCommand> {
        let command = DirectCommand::over_a_card(text)?;
        let plan = self.open_card().await?;
        match command {
            DirectCommand::ConfirmStep(verb) => only_does(&plan, verb).then_some(command),
            _ => Some(command),
        }
    }

    /// The refusal `text` is to the open card: « annule », « laisse
    /// tomber ». With no card open, these words are not one; nor is
    /// « supprime » over a card that asks anything else, which is a request.
    pub(super) async fn refusal(&self, text: &str) -> Option<Refusal> {
        let refusal = Refusal::recognize(text)?;
        let plan = self.open_card().await?;
        match refusal {
            Refusal::Plain | Refusal::Unsure | Refusal::Verb(StepVerb::Cancel) => Some(refusal),
            Refusal::Verb(verb) => only_does(&plan, verb).then_some(refusal),
        }
    }

    /// Refuses the open card, or leaves it open and says that Jarvis did not
    /// understand: « annule » to a card that asks to cancel something may as
    /// well accept, and « d'accord, attends » says neither.
    pub(super) async fn refuse_card(&self, refusal: Refusal, lang: Lang) {
        let unclear = match refusal {
            Refusal::Plain => false,
            Refusal::Unsure => true,
            Refusal::Verb(verb) => self
                .open_card()
                .await
                .is_some_and(|plan| only_does(&plan, verb)),
        };
        if unclear {
            self.confirm(self.not_taken(), lang);
            return;
        }
        if self.decide_card(DirectCommand::No, None).await != Some(SpokenAnswer::Decided) {
            tracing::debug!("a refusal came as its card closed");
        }
    }

    /// What tells the user that their words did not accept the open card: to
    /// say it again, or, when it takes no « oui » by voice (ADR-0156), to
    /// answer on screen, as saying it again would do nothing.
    pub(super) fn not_taken(&self) -> Confirmation {
        let on_screen = self
            .cards
            .pending()
            .first()
            .is_some_and(|card| !card.spoken_yes);
        if on_screen {
            Confirmation::OnScreen
        } else {
            Confirmation::Unclear
        }
    }

    /// Whether « oui », `spoken`, may be Jarvis's own question heard back:
    /// said before he was done asking, with too little that he did not say.
    pub(super) async fn may_be_his_voice(&self, spoken: &Spoken) -> bool {
        let Some(card) = self.open_card().await else {
            return false;
        };
        spoken
            .may_echo(&card.announcement)
            .is_some_and(|rings_for| {
                let shared = self.shared.lock();
                shared.said.said_over(&card.id, spoken, rings_for)
            })
    }

    /// Whether the user was already saying `command`, `spoken`, a « oui » or
    /// a step confirmed, when the open card asked: it may be for something
    /// else. A step the card does not ask for is a request, whenever it began.
    pub(super) async fn began_before_the_card(
        &self,
        command: DirectCommand,
        spoken: &Spoken,
    ) -> bool {
        let Some(card) = self.open_card().await else {
            return false;
        };
        if let DirectCommand::ConfirmStep(verb) = command
            && !only_does(&card, verb)
        {
            return false;
        }
        self.shared.lock().said.asked_during(&card.id, spoken.at)
    }

    /// Answers the card the running turn waits on with `command`, a « oui »,
    /// a « non » or a step confirmed; `None` when no turn runs, or for
    /// any other command.
    ///
    /// A « oui » `spoken`, its speech ended before the card asked is for an
    /// earlier one, whose transcript comes late: it answers nothing, as one
    /// said with no card open. A « non » always counts.
    pub(super) async fn decide_card(
        &self,
        command: DirectCommand,
        spoken: Option<&Spoken>,
    ) -> Option<SpokenAnswer> {
        let (decision, verb) = match command {
            DirectCommand::Yes => (UserDecision::AllowOnce, None),
            DirectCommand::No => (UserDecision::Deny, None),
            DirectCommand::ConfirmStep(verb) => (UserDecision::AllowOnce, Some(verb)),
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
            | DirectCommand::Presence => return None,
        };
        let turn_id = self.running_turn().await?;
        if decision != UserDecision::Deny
            && let Some(spoken) = spoken
        {
            // The next card may open meanwhile: this is not for it.
            let Some(card) = self.open_card().await else {
                return Some(if verb.is_some() {
                    SpokenAnswer::AnotherStep
                } else {
                    SpokenAnswer::NoCard
                });
            };
            if !self.shared.lock().said.asked_by(&card.id, spoken.at.end_ms) {
                tracing::debug!("yes said before the card asked: ignored");
                return Some(SpokenAnswer::NoCard);
            }
        }
        let heard = self
            .shared
            .lock()
            .said
            .heard_plans(&turn_id, spoken.map(|spoken| spoken.at.end_ms));
        let answer = match verb {
            None => self.cards.decide_open(&turn_id, decision, &heard),
            Some(verb) => self.cards.confirm_step(&turn_id, verb, &heard),
        };
        if answer == SpokenAnswer::Decided {
            self.listen.on_activity().await;
        }
        Some(answer)
    }
}
