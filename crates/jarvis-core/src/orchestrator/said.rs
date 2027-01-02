//! What the voice says of the running turn, and the card the turn asks:
//! where its sentences end in the answer, and which questions were heard.

use std::time::Duration;

use jarvis_protocol::{Millis, PlanId, Timestamp, TurnId};

use super::spoken::{RINGS_FOR, Spoken, SpokenAt};

/// Where each sentence the voice took of a turn ends in its answer, in
/// the order the voice took them: `tts.sentence` gives the index, the HUD
/// gets the end (`speech.sentence`).
#[derive(Debug, Default)]
pub(super) struct Said {
    turn_id: Option<TurnId>,
    ends: Vec<u32>,
    /// The plans of that turn whose question was said to its end, and when
    /// it ended: a spoken « oui » answers a card the user heard (ADR-0251).
    heard: Vec<(PlanId, Timestamp)>,
    /// The last question of that turn Jarvis stopped asking.
    stopped: Option<Stopped>,
    /// The question of that turn the voice says now, if any.
    question: Option<Question>,
    /// The last card of that turn, and when it asked: a « oui » begun
    /// earlier is for something else.
    card: Option<(PlanId, Timestamp)>,
}

/// The question a card asks, said under an id of its own: the voice then
/// reports its end while the turn waits for the answer.
#[derive(Debug)]
struct Question {
    speech_id: TurnId,
    plan_id: PlanId,
    /// Its voice was stopped: the user did not hear its step whole.
    cut: bool,
}

/// A question Jarvis no longer asks: said whole, cut, or without a sound.
#[derive(Debug)]
struct Stopped {
    plan_id: PlanId,
    at: Timestamp,
    how: Stop,
}

/// How Jarvis stopped asking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    /// He said the question to its end.
    Whole,
    /// Words over his voice, or a command, cut it: words begun before may be
    /// his own, one of them misheard having cut him.
    Cut,
    /// The question made no sound: his last words are any of the turn's, so
    /// any « oui » may be one of them, misheard.
    Unsaid,
}

/// What the voice is done with, or made no sound of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Speech {
    /// Words of an answer.
    Answer,
    /// A card's question.
    Question,
    /// A card's question, stopped or refused before its end.
    CutQuestion,
}

impl Question {
    fn speech(&self) -> Speech {
        if self.cut {
            Speech::CutQuestion
        } else {
            Speech::Question
        }
    }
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
                // A copy: kept past the turn that lends it.
                turn_id: Some(turn_id.clone()),
                ..Self::default()
            };
        }
    }

    /// `plan_id`, a plan of `turn_id`, asks the user on a card from now on.
    pub(super) fn opens_card(&mut self, turn_id: &TurnId, plan_id: &PlanId, now: Timestamp) {
        self.reads(turn_id);
        // A copy: kept until the card closes.
        self.card = Some((plan_id.clone(), now));
    }

    /// When the card of `plan_id` asked, once it was seen to.
    fn asked_at(&self, plan_id: &PlanId) -> Option<Timestamp> {
        self.card
            .as_ref()
            .filter(|(asked, _)| asked == plan_id)
            .map(|(_, at_ms)| *at_ms)
    }

    /// Whether the card of `plan_id` was already asked when the user spoke,
    /// at `said_at_ms`: a card not seen asked yet was not.
    pub(super) fn asked_by(&self, plan_id: &PlanId, said_at_ms: Timestamp) -> bool {
        self.asked_at(plan_id)
            .is_some_and(|at_ms| at_ms <= said_at_ms)
    }

    /// Whether the user was already speaking when the card of `plan_id`
    /// asked, as far as `spoken` tells.
    pub(super) fn asked_during(&self, plan_id: &PlanId, spoken: SpokenAt) -> bool {
        self.asked_at(plan_id)
            .is_some_and(|at_ms| spoken.went_on_at(at_ms))
    }

    /// The voice is handed the announcement of `plan_id`, a plan of
    /// `turn_id` that waits on a card, under `speech_id`.
    pub(super) fn asks(&mut self, turn_id: &TurnId, plan_id: &PlanId, speech_id: &TurnId) {
        self.reads(turn_id);
        self.question = Some(Question {
            // Copies: the question outlives the caller's ids.
            speech_id: speech_id.clone(),
            plan_id: plan_id.clone(),
            cut: false,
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

    /// The voice ended `speech_id` at `now`: what it was. A question said to
    /// its end was heard from then on.
    pub(super) fn question_ended(&mut self, speech_id: &TurnId, now: Timestamp) -> Speech {
        let Some(question) = self.take_question(speech_id) else {
            return Speech::Answer;
        };
        let speech = question.speech();
        if !question.cut {
            self.stopped = Some(Stopped {
                plan_id: question.plan_id.clone(),
                at: now,
                how: Stop::Whole,
            });
            self.heard.push((question.plan_id, now));
        }
        speech
    }

    /// The voice is stopped at `now`: the user does not hear the question
    /// still being said, or still to come, whole (ADR-0251). Each stop counts:
    /// after one, his words may still sound, and be cut again.
    pub(super) fn question_cut(&mut self, now: Timestamp) {
        if let Some(question) = &mut self.question {
            question.cut = true;
            self.stopped = Some(Stopped {
                plan_id: question.plan_id.clone(),
                at: now,
                how: Stop::Cut,
            });
        }
    }

    /// `speech_id` made no sound, or the voice refused it, at `now`: what it
    /// was. The user did not hear a question of the turn.
    pub(super) fn question_never_sounded(&mut self, speech_id: &TurnId, now: Timestamp) -> Speech {
        let Some(question) = self.take_question(speech_id) else {
            return Speech::Answer;
        };
        let speech = question.speech();
        self.stopped = Some(Stopped {
            plan_id: question.plan_id,
            at: now,
            how: Stop::Unsaid,
        });
        speech
    }

    /// Whether a question of `turn_id` is still to come after its words.
    pub(super) fn has_question_of(&self, turn_id: &TurnId) -> bool {
        self.question.is_some() && self.turn_id.as_ref() == Some(turn_id)
    }

    /// The turn whose sentences the voice took, if it took one.
    pub(super) fn read_turn(&self) -> Option<&TurnId> {
        self.turn_id.as_ref().filter(|_| !self.ends.is_empty())
    }

    /// Forgets the question of `turn_id` still to come or being said, as the
    /// turn is interrupted; returns the id it is said under.
    pub(super) fn drop_question_of(&mut self, turn_id: &TurnId) -> Option<TurnId> {
        self.question
            .take_if(|_| self.turn_id.as_ref() == Some(turn_id))
            .map(|question| question.speech_id)
    }

    /// The question said under `speech_id`, which is over.
    fn take_question(&mut self, speech_id: &TurnId) -> Option<Question> {
        self.question
            .take_if(|question| &question.speech_id == speech_id)
    }

    /// The plans of `turn_id` whose question the user had heard to its end
    /// when the answer was given, at `answered_at_ms`.
    pub(super) fn heard_plans(&self, turn_id: &TurnId, answered_at_ms: Timestamp) -> Vec<PlanId> {
        if self.turn_id.as_ref() != Some(turn_id) {
            return Vec::new();
        }
        self.heard
            .iter()
            .filter(|(_, ended)| *ended <= answered_at_ms)
            .map(|(plan_id, _)| plan_id.clone())
            .collect()
    }

    /// Whether `spoken` was over before Jarvis had stopped asking `plan_id`
    /// for `rings_for`, though its transcript may come after: it may be his
    /// echo. For [`RINGS_FOR`] when it began before a cut, or when words of his may have been taken out of
    /// it (« … Vassy, je le fais ? » heard « Vas-y, je le fais »).
    pub(super) fn said_over(&self, plan_id: &PlanId, spoken: &Spoken, rings_for: Duration) -> bool {
        let asks = self
            .question
            .as_ref()
            .is_some_and(|question| &question.plan_id == plan_id && !question.cut);
        asks || self.stopped.as_ref().is_some_and(|stopped| {
            let may_be_his = match stopped.how {
                Stop::Whole => spoken.may_lack_his(stopped.at),
                Stop::Cut => spoken.at.may_begin_before(stopped.at),
                Stop::Unsaid => true,
            };
            let rings_for = if may_be_his { RINGS_FOR } else { rings_for };
            &stopped.plan_id == plan_id && spoken.at.end_ms < stopped.at.plus(Millis::of(rings_for))
        })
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
