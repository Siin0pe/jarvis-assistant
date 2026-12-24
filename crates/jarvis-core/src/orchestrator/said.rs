//! What the voice says of the running turn, and the card the turn asks:
//! where its sentences end in the answer, and which questions were heard.

use jarvis_protocol::{PlanId, Timestamp, TurnId};

/// Where each sentence the voice took of a turn ends in its answer, in
/// the order the voice took them: `tts.sentence` gives the index, the HUD
/// gets the end (`speech.sentence`).
#[derive(Debug, Default)]
pub(super) struct Said {
    turn_id: Option<TurnId>,
    ends: Vec<u32>,
    /// The plans of that turn whose announcement the voice took: a spoken
    /// « oui » answers a card the user heard (ADR-0106).
    announced: Vec<PlanId>,
    /// The question of that turn the voice says now, if any.
    question: Option<Question>,
    /// The last card of that turn, and when it asked: a « oui » said
    /// earlier is for something else.
    card: Option<(PlanId, Timestamp)>,
}

/// The question a card asks, said under an id of its own: the voice then
/// reports its end while the turn waits for the answer.
#[derive(Debug)]
struct Question {
    speech_id: TurnId,
    plan_id: PlanId,
}

impl Said {
    /// The voice takes the next sentence of `turn_id`, which ends at `end`
    /// in its answer. The first sentence of another turn starts the list
    /// again: the voice ends a turn when it takes another one's sentence.
    pub(super) fn takes(&mut self, turn_id: &TurnId, end: u32) {
        self.reads(turn_id);
        self.ends.push(end);
    }

    /// What the voice says is `turn_id`'s: what is kept of another turn goes.
    fn reads(&mut self, turn_id: &TurnId) {
        if self.turn_id.as_ref() != Some(turn_id) {
            *self = Self {
                turn_id: Some(turn_id.clone()),
                ..Self::default()
            };
        }
    }

    /// `plan_id`, a plan of `turn_id`, asks the user on a card from now on.
    pub(super) fn opens_card(&mut self, turn_id: &TurnId, plan_id: &PlanId, now: Timestamp) {
        self.reads(turn_id);
        self.card = Some((plan_id.clone(), now));
    }

    /// Whether the card of `plan_id` was already asked when the user spoke,
    /// at `said_at_ms`: a card not seen asked yet was not.
    pub(super) fn asked_by(&self, plan_id: &PlanId, said_at_ms: Timestamp) -> bool {
        self.card
            .as_ref()
            .is_some_and(|(asked, at_ms)| asked == plan_id && *at_ms <= said_at_ms)
    }

    /// The voice is handed the announcement of `plan_id`, a plan of
    /// `turn_id` that waits on a card, under `speech_id`.
    pub(super) fn asks(&mut self, turn_id: &TurnId, plan_id: &PlanId, speech_id: &TurnId) {
        self.reads(turn_id);
        self.announced.push(plan_id.clone());
        self.question = Some(Question {
            speech_id: speech_id.clone(),
            plan_id: plan_id.clone(),
        });
    }

    /// The turn whose words the voice says under `speech_id`: the turn that
    /// asks for its question, `speech_id` itself otherwise.
    pub(super) fn speaker_of(&self, speech_id: &TurnId) -> TurnId {
        self.question
            .as_ref()
            .filter(|question| &question.speech_id == speech_id)
            .and(self.turn_id.as_ref())
            .unwrap_or(speech_id)
            .clone()
    }

    /// The voice ended `speech_id`: whether it was a question of the turn.
    pub(super) fn question_ended(&mut self, speech_id: &TurnId) -> bool {
        self.question
            .take_if(|question| &question.speech_id == speech_id)
            .is_some()
    }

    /// The question still being said was cut, or the voice refused it: the
    /// user did not hear its step whole (ADR-0106).
    pub(super) fn question_unheard(&mut self) {
        if let Some(question) = &self.question {
            self.announced.retain(|plan| plan != &question.plan_id);
        }
    }

    /// The plans of `turn_id` whose announcement the voice took.
    pub(super) fn heard_plans(&self, turn_id: &TurnId) -> Vec<PlanId> {
        if self.turn_id.as_ref() == Some(turn_id) {
            self.announced.clone()
        } else {
            Vec::new()
        }
    }

    /// Where the sentence `index` the voice took of `turn_id` ends in its
    /// answer; `None` for a turn the voice is not reading.
    pub(super) fn said_end(&self, turn_id: &TurnId, index: u32) -> Option<u32> {
        if self.turn_id.as_ref() != Some(turn_id) {
            return None;
        }
        self.ends.get(usize::try_from(index).ok()?).copied()
    }
}
